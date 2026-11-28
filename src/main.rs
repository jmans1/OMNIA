mod config;
mod providers;
mod router;
mod security;
mod storage;
use anyhow::Result;
use config::Settings;
use crossterm::{
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use providers::{ChatMessage, ClaudeProvider, GeminiProvider, MessageRole, ProviderManager};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Terminal,
};
use router::{Router, RoutingOutcome};
use std::{
    io::{stderr, stdout, Stdout, Write},
    time::{Duration, Instant},
};
use storage::{SessionSummary, Storage};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

fn handle_key_command() -> Result<bool> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("key") {
        return Ok(false);
    }
    let action = args.next().unwrap_or_default();
    let provider = args
        .next()
        .unwrap_or_else(|| "gemini".to_string())
        .trim_end_matches(|character| matches!(character, '\\' | '/'))
        .to_string();

    match action.as_str() {
        "set" => {
            eprint!("Paste or type the {provider} API key (* masks input): ");
            stderr().flush()?;
            crossterm::terminal::enable_raw_mode()?;
            if let Err(error) = execute!(stdout(), EnableBracketedPaste) {
                let _ = crossterm::terminal::disable_raw_mode();
                return Err(error.into());
            }
            let read_result = (|| -> Result<String> {
                let mut secret = String::new();
                loop {
                    match event::read()? {
                        Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                            KeyCode::Enter => break,
                            KeyCode::Esc => anyhow::bail!("Key entry cancelled"),
                            KeyCode::Backspace => {
                                if secret.pop().is_some() {
                                    let mut output = stderr();
                                    write!(output, "\x08 \x08")?;
                                    output.flush()?;
                                }
                            }
                            KeyCode::Char(c) => {
                                secret.push(c);
                                let mut output = stderr();
                                write!(output, "*")?;
                                output.flush()?;
                            }
                            _ => {}
                        },
                        Event::Paste(text) => {
                            let pasted = text.trim();
                            secret.push_str(pasted);
                            let mut output = stderr();
                            for _ in pasted.chars() {
                                write!(output, "*")?;
                            }
                            output.flush()?;
                        }
                        _ => {}
                    }
                }
                Ok(secret)
            })();
            let paste_restore_result = execute!(stdout(), DisableBracketedPaste);
            let restore_result = crossterm::terminal::disable_raw_mode();
            eprintln!();
            paste_restore_result?;
            restore_result?;
            let secret = read_result?;
            if secret.trim().is_empty() {
                anyhow::bail!("API key cannot be empty");
            }
            security::ApiKeyManager::save(&provider, secret.trim())?;
            let saved_key = security::ApiKeyManager::load(&provider)?;
            if saved_key != secret.trim() {
                anyhow::bail!("Could not verify the saved {provider} API key");
            }
            println!("Saved and verified {provider} API key in the operating system credential store.");
        }
        "delete" => {
            security::ApiKeyManager::delete(&provider)?;
            println!("Deleted {provider} API key from the operating system credential store.");
        }
        "check" => match security::ApiKeyManager::load(&provider) {
            Ok(_key) => println!("A {provider} API key is present and readable in the operating system credential store."),
            Err(_) => anyhow::bail!("No readable {provider} API key is present in the operating system credential store"),
        },
        _ => anyhow::bail!("Usage: omnia key <set|check|delete> [provider]"),
    }
    Ok(true)
}

enum KeyDialog {
    Menu {
        provider: String,
        name: String,
        has_key: bool,
    },
    Entry {
        provider: String,
        name: String,
        secret: String,
    },
    Delete {
        provider: String,
        name: String,
    },
}

struct App {
    input: String,
    input_cursor: usize,
    messages: Vec<String>,
    conversation: Vec<ChatMessage>,
    pending: Option<tokio::sync::oneshot::Receiver<RoutingOutcome>>,
    pending_task: Option<tokio::task::JoinHandle<()>>,
    providers: Vec<(String, String)>,
    active_provider: String,
    session_id: i64,
    sessions: Vec<SessionSummary>,
    running: bool,
    scroll: u16,
    scroll_limit: u16,
    clock: String,
    session_picker: bool,
    session_picker_index: usize,
    delete_session_id: Option<i64>,
    key_dialog: Option<KeyDialog>,
}

impl App {
    fn new(active_provider: String, session_id: i64, conversation: Vec<ChatMessage>) -> Self {
        let mut app = Self {
            input: String::new(),
            input_cursor: 0,
            messages: vec![
                "OMNIA v0.1.0".into(),
                "Unified AI Gateway".into(),
                String::new(),
                "Welcome to OMNIA!".into(),
                "Your AI workspace is ready.".into(),
                String::new(),
                "SYSTEM: Waiting for your first message.".into(),
            ],
            conversation: Vec::new(),
            pending: None,
            pending_task: None,
            providers: Vec::new(),
            active_provider,
            session_id,
            sessions: Vec::new(),
            running: true,
            scroll: 0,
            scroll_limit: 0,
            clock: current_local_time(),
            session_picker: false,
            session_picker_index: 0,
            delete_session_id: None,
            key_dialog: None,
        };
        app.replace_conversation(conversation);
        app
    }

    fn replace_conversation(&mut self, conversation: Vec<ChatMessage>) {
        self.scroll = 0;
        self.clear_input();
        self.conversation = conversation;
        self.messages = vec![
            "OMNIA v0.1.0".into(),
            "Unified AI Gateway · Type a message to begin".into(),
            "SYSTEM: Local conversation history is enabled.".into(),
        ];
        for message in &self.conversation {
            match message.role {
                MessageRole::User => self.messages.push(format!("YOU: {}", message.content)),
                MessageRole::Assistant => self.messages.push(format!("OMNIA: {}", message.content)),
                MessageRole::System => self.messages.push(format!("SYSTEM: {}", message.content)),
            }
        }
    }

    fn switch_session(&mut self, session_id: i64, storage: &Storage) -> Result<()> {
        let conversation = storage.load_messages(session_id)?;
        self.session_id = session_id;
        self.replace_conversation(conversation);
        self.messages
            .push(format!("SYSTEM: Opened session {session_id}."));
        Ok(())
    }

    fn refresh_sessions(&mut self, storage: &Storage) -> Result<()> {
        self.sessions = storage.list_sessions(12)?;
        Ok(())
    }

    fn clear_input(&mut self) {
        self.input.clear();
        self.input_cursor = 0;
    }

    fn insert_input(&mut self, text: &str) {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        for character in normalized.chars() {
            if character == '\n' || !character.is_control() {
                self.input.insert(self.input_cursor, character);
                self.input_cursor += character.len_utf8();
            } else if character == '\t' {
                self.input.insert(self.input_cursor, ' ');
                self.input_cursor += 1;
            }
        }
    }

    fn backspace(&mut self) {
        if let Some((index, _)) = self.input[..self.input_cursor].char_indices().next_back() {
            self.input.drain(index..self.input_cursor);
            self.input_cursor = index;
        }
    }

    fn delete(&mut self) {
        if let Some(character) = self.input[self.input_cursor..].chars().next() {
            let end = self.input_cursor + character.len_utf8();
            self.input.drain(self.input_cursor..end);
        }
    }

    fn move_cursor_left(&mut self) {
        if let Some((index, _)) = self.input[..self.input_cursor].char_indices().next_back() {
            self.input_cursor = index;
        }
    }

    fn move_cursor_right(&mut self) {
        if let Some(character) = self.input[self.input_cursor..].chars().next() {
            self.input_cursor += character.len_utf8();
        }
    }

    fn move_cursor_home(&mut self) {
        self.input_cursor = self.input[..self.input_cursor]
            .rfind('\n')
            .map_or(0, |index| index + 1);
    }

    fn move_cursor_end(&mut self) {
        self.input_cursor += self.input[self.input_cursor..]
            .find('\n')
            .unwrap_or_else(|| self.input.len() - self.input_cursor);
    }

    fn move_cursor_vertical(&mut self, direction: isize) {
        let prefix = &self.input[..self.input_cursor];
        let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
        let column = UnicodeWidthStr::width(&self.input[line_start..self.input_cursor]);

        let (target_start, target_end) = if direction < 0 {
            if line_start == 0 {
                return;
            }
            let target_end = line_start - 1;
            let target_start = self.input[..target_end]
                .rfind('\n')
                .map_or(0, |index| index + 1);
            (target_start, target_end)
        } else {
            let target_start = self.input[self.input_cursor..]
                .find('\n')
                .map(|index| self.input_cursor + index + 1);
            let Some(target_start) = target_start else {
                return;
            };
            let target_end = self.input[target_start..]
                .find('\n')
                .map_or(self.input.len(), |index| target_start + index);
            (target_start, target_end)
        };

        let line = &self.input[target_start..target_end];
        let mut width = 0;
        let mut target_cursor = line.len();
        for (index, character) in line.char_indices() {
            let character_width = UnicodeWidthChar::width(character).unwrap_or(0);
            if width + character_width > column {
                target_cursor = index;
                break;
            }
            width += character_width;
            target_cursor = index + character.len_utf8();
        }
        self.input_cursor = target_start + target_cursor;
    }

    fn cancel_pending(&mut self) {
        self.pending = None;
        if let Some(task) = self.pending_task.take() {
            task.abort();
        }
    }

    fn send_to_provider(
        &mut self,
        provider_manager: &ProviderManager,
        runtime: &tokio::runtime::Runtime,
        settings: &Settings,
        storage: &Storage,
    ) {
        let message = self.input.trim().to_string();
        if message.is_empty() {
            return;
        }

        let user_message = ChatMessage {
            role: MessageRole::User,
            content: message,
        };
        if let Err(error) = storage.append_message(self.session_id, &user_message) {
            self.messages
                .push(format!("SYSTEM: Could not save message: {error}"));
            return;
        }
        self.messages.push(format!("YOU: {}", user_message.content));
        self.clear_input();
        self.scroll = 0;
        self.conversation.push(user_message);

        let context_limit = settings.context_window_messages.max(2);
        let context_start = self.conversation.len().saturating_sub(context_limit);
        let attempts = match Router::build_attempts(provider_manager, settings) {
            Ok(attempts) => attempts,
            Err(error) => {
                self.messages
                    .push(format!("SYSTEM: Could not route request: {error}"));
                return;
            }
        };
        let context_messages = self.conversation[context_start..].to_vec();
        let (sender, receiver) = tokio::sync::oneshot::channel();
        self.pending_task = Some(runtime.spawn(async move {
            let outcome = Router::chat(attempts, context_messages).await;
            let _ = sender.send(outcome);
        }));
        self.pending = Some(receiver);
        self.messages.push("SYSTEM: Waiting for provider...".into());
    }

    fn poll_provider(&mut self, storage: &Storage) {
        let Some(receiver) = &mut self.pending else {
            return;
        };
        match receiver.try_recv() {
            Ok(outcome) => {
                self.pending = None;
                self.pending_task = None;
                self.scroll = 0;
                if let Some(waiting) = self
                    .messages
                    .iter()
                    .rposition(|message| message == "SYSTEM: Waiting for provider...")
                {
                    self.messages.remove(waiting);
                }
                for failure in &outcome.failures {
                    self.messages.push(format!(
                        "SYSTEM: {} failed; trying next provider: {}",
                        failure.provider, failure.reason
                    ));
                }
                if let Some(response) = outcome.response {
                    let assistant_message = ChatMessage {
                        role: MessageRole::Assistant,
                        content: response.content.clone(),
                    };
                    self.conversation.push(assistant_message.clone());
                    if let Err(error) = storage.append_message(self.session_id, &assistant_message)
                    {
                        self.messages
                            .push(format!("SYSTEM: Could not save assistant reply: {error}"));
                    }
                    self.messages.push(format!(
                        "{} ({}) : {}",
                        response.provider, response.model, response.content
                    ));
                } else {
                    let failures = outcome
                        .failures
                        .iter()
                        .map(|failure| format!("{}: {}", failure.provider, failure.reason))
                        .collect::<Vec<_>>()
                        .join(" | ");
                    self.messages
                        .push(format!("SYSTEM: All providers failed: {failures}"));
                }
            }
            Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                self.pending = None;
                self.pending_task = None;
                self.messages
                    .push("SYSTEM: Provider task ended unexpectedly.".into());
            }
            Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {}
        }
    }
}

fn ui(frame: &mut ratatui::Frame, app: &mut App) {
    const INPUT_HEIGHT: u16 = 5;
    let minimum_height = 8 + INPUT_HEIGHT;
    if frame.area().width < 60 || frame.area().height < minimum_height {
        let notice = Paragraph::new(format!(
            "Resize terminal to at least 60 columns by {minimum_height} rows."
        ))
        .block(Block::default().title(" OMNIA ").borders(Borders::ALL));
        frame.render_widget(notice, frame.area());
        return;
    }

    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(INPUT_HEIGHT),
            Constraint::Length(2),
        ])
        .split(frame.area());

    let header_block = Block::default().borders(Borders::ALL);
    frame.render_widget(header_block.clone(), main_layout[0]);
    let header_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(40),
            Constraint::Percentage(20),
            Constraint::Percentage(40),
        ])
        .split(header_block.inner(main_layout[0]));
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            "OMNIA",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" · Unified AI Gateway"),
    ]));
    frame.render_widget(header, header_layout[0]);
    frame.render_widget(
        Paragraph::new(app.clock.as_str())
            .alignment(Alignment::Center)
            .style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        header_layout[1],
    );
    frame.render_widget(
        Paragraph::new(format!(
            "Provider: {}",
            app.providers
                .iter()
                .find(|(id, _)| id == &app.active_provider)
                .map(|(_, name)| name.as_str())
                .unwrap_or(&app.active_provider)
        ))
        .alignment(Alignment::Right)
        .style(Style::default().fg(Color::DarkGray)),
        header_layout[2],
    );

    // MAIN CONTENT
    let content = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(25), Constraint::Percentage(75)])
        .split(main_layout[1]);

    // SIDEBAR
    let mut sessions = vec![ListItem::new(" PROVIDERS · Tab to switch")];
    sessions.extend(app.providers.iter().map(|(id, name)| {
        let marker = if id == &app.active_provider { "*" } else { " " };
        ListItem::new(format!("{marker} {name}"))
    }));
    sessions.push(ListItem::new(""));
    sessions.push(ListItem::new(" API KEYS · Ctrl+K"));
    sessions.push(ListItem::new(" Set · replace · delete"));
    sessions.push(ListItem::new(""));
    sessions.push(ListItem::new(" RECENT CHATS · F3"));
    sessions.extend(app.sessions.iter().map(|session| {
        let marker = if session.id == app.session_id {
            "*"
        } else {
            " "
        };
        ListItem::new(format!(
            "{marker} {} · {}",
            session.title,
            session
                .updated_at
                .split_whitespace()
                .next()
                .unwrap_or_default()
        ))
    }));

    let sidebar = List::new(sessions)
        .block(Block::default().title(" WORKSPACE ").borders(Borders::ALL))
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );

    frame.render_widget(sidebar, content[0]);

    // CHAT
    let chat_width = content[1].width.saturating_sub(2);
    let chat_height = content[1].height.saturating_sub(2) as usize;
    let chat_lines = wrap_chat_messages(&app.messages, chat_width);
    app.scroll_limit = chat_lines
        .len()
        .saturating_sub(chat_height)
        .min(u16::MAX as usize) as u16;
    app.scroll = app.scroll.min(app.scroll_limit);
    let scroll_from_top = app.scroll_limit.saturating_sub(app.scroll);
    let chat =
        Paragraph::new(chat_lines).block(Block::default().title(" CHAT ").borders(Borders::ALL));
    let chat = chat.scroll((scroll_from_top, 0));

    frame.render_widget(chat, content[1]);

    // INPUT
    let input_block = Block::default()
        .title(" MESSAGE · Enter send · Shift+Enter newline ")
        .borders(Borders::ALL);
    let input_inner = input_block.inner(main_layout[2]);
    let input_width = input_inner.width.max(1);
    let input_height = input_inner.height.max(1);
    let prefix = &app.input[..app.input_cursor];
    let cursor_line = prefix
        .chars()
        .filter(|character| *character == '\n')
        .count();
    let cursor_col = UnicodeWidthStr::width(prefix.rsplit('\n').next().unwrap_or_default());
    let vertical_scroll = cursor_line.saturating_sub(input_height.saturating_sub(1) as usize);
    let horizontal_scroll = cursor_col.saturating_sub(input_width.saturating_sub(1) as usize);
    let input = Paragraph::new(app.input.as_str())
        .style(Style::default().fg(Color::White))
        .block(input_block)
        .scroll((
            vertical_scroll.min(u16::MAX as usize) as u16,
            horizontal_scroll.min(u16::MAX as usize) as u16,
        ));

    frame.render_widget(input, main_layout[2]);
    if input_inner.width > 0 && input_inner.height > 0 {
        frame.set_cursor_position((
            input_inner.x
                + cursor_col
                    .saturating_sub(horizontal_scroll)
                    .min(input_width.saturating_sub(1) as usize) as u16,
            input_inner.y
                + cursor_line
                    .saturating_sub(vertical_scroll)
                    .min(input_height.saturating_sub(1) as usize) as u16,
        ));
    }

    // FOOTER
    let footer = Paragraph::new(
        "Enter send · Shift+Enter newline · Tab provider · Ctrl+N new · Ctrl+O/F3 chats · D delete selected · Ctrl+K API keys · Esc quit · Scroll",
    )
    .style(Style::default().fg(Color::DarkGray))
    .wrap(Wrap { trim: true });

    frame.render_widget(footer, main_layout[3]);

    if app.session_picker || app.delete_session_id.is_some() || app.key_dialog.is_some() {
        let area = centered_rect(70, 60, frame.area());
        frame.render_widget(Clear, area);
        let (title, lines): (&str, Vec<Line<'static>>) = if app.session_picker {
            let mut lines = vec![Line::from(
                "↑/↓ select · Enter open · D delete selected · Esc cancel",
            )];
            lines.extend(app.sessions.iter().enumerate().map(|(index, session)| {
                let marker = if index == app.session_picker_index {
                    "▶ "
                } else {
                    "  "
                };
                Line::from(format!(
                    "{marker}{} · {}",
                    session.title, session.updated_at
                ))
            }));
            (" OPEN CHAT ", lines)
        } else if app.delete_session_id.is_some() {
            (
                " DELETE CHAT ",
                vec![
                    Line::from("Permanently delete the selected chat and its saved messages?"),
                    Line::from("Y confirm · N/Esc cancel"),
                ],
            )
        } else {
            match app.key_dialog.as_ref().expect("key dialog exists") {
                KeyDialog::Menu { name, has_key, .. } => (
                    " API KEY ",
                    vec![
                        Line::from(format!("Provider: {name}")),
                        Line::from(if *has_key {
                            "A key is stored securely."
                        } else {
                            "No key is stored."
                        }),
                        Line::from("1) Set or replace key"),
                        Line::from("D) Delete stored key"),
                        Line::from("Esc) Close"),
                    ],
                ),
                KeyDialog::Entry { name, secret, .. } => (
                    " SET API KEY ",
                    vec![
                        Line::from(format!(
                            "Enter {name} API key (input is hidden): {}",
                            "•".repeat(secret.chars().count())
                        )),
                        Line::from("Enter save · Esc cancel · Paste is supported"),
                    ],
                ),
                KeyDialog::Delete { name, .. } => (
                    " DELETE API KEY ",
                    vec![
                        Line::from(format!("Delete the securely stored {name} key?")),
                        Line::from("Y confirm · N/Esc cancel"),
                    ],
                ),
            }
        };
        frame.render_widget(
            Paragraph::new(lines)
                .block(Block::default().title(title).borders(Borders::ALL))
                .wrap(Wrap { trim: true }),
            area,
        );
    }
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    )
}

fn current_local_time() -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }

        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(system_time: *mut SystemTime);
        }

        let mut local = SystemTime::default();
        // SAFETY: `local` is a valid writable SYSTEMTIME value for this Windows API call.
        unsafe { GetLocalTime(&mut local) };
        format!("{:02}:{:02}:{:02}", local.hour, local.minute, local.second)
    }

    #[cfg(not(windows))]
    {
        std::process::Command::new("date")
            .arg("+%H:%M:%S")
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .filter(|time| !time.is_empty())
            .unwrap_or_else(|| "--:--:--".to_string())
    }
}

fn delete_selected_session(app: &mut App, storage: &Storage, session_id: i64) -> Result<()> {
    let deleting_active = session_id == app.session_id;
    storage.delete_session(session_id)?;
    app.refresh_sessions(storage)?;
    if deleting_active {
        if let Some(next) = app.sessions.first().map(|session| session.id) {
            app.switch_session(next, storage)?;
        } else {
            app.session_id = storage.create_session()?;
            app.replace_conversation(Vec::new());
        }
    }
    app.messages
        .push("SYSTEM: Selected conversation deleted.".into());
    app.refresh_sessions(storage)?;
    app.delete_session_id = None;
    Ok(())
}

fn open_key_dialog(app: &mut App) {
    let provider = app.active_provider.clone();
    let name = app
        .providers
        .iter()
        .find(|(id, _)| id == &provider)
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| provider.clone());
    let has_key = security::ApiKeyManager::load(&provider).is_ok();
    app.key_dialog = Some(KeyDialog::Menu {
        provider,
        name,
        has_key,
    });
}

fn handle_modal_key(
    app: &mut App,
    key: crossterm::event::KeyEvent,
    storage: &Storage,
) -> Result<bool> {
    if app.session_picker {
        match key.code {
            KeyCode::Esc => app.session_picker = false,
            KeyCode::Up => app.session_picker_index = app.session_picker_index.saturating_sub(1),
            KeyCode::Down => {
                app.session_picker_index =
                    (app.session_picker_index + 1).min(app.sessions.len().saturating_sub(1))
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                app.delete_session_id = app
                    .sessions
                    .get(app.session_picker_index)
                    .map(|session| session.id);
                app.session_picker = false;
            }
            KeyCode::Enter => {
                if let Some(session) = app.sessions.get(app.session_picker_index) {
                    app.switch_session(session.id, storage)?;
                }
                app.session_picker = false;
            }
            _ => {}
        }
        return Ok(true);
    }
    if let Some(session_id) = app.delete_session_id {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                delete_selected_session(app, storage, session_id)?
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => app.delete_session_id = None,
            _ => {}
        }
        return Ok(true);
    }
    let Some(dialog) = app.key_dialog.take() else {
        return Ok(false);
    };
    app.key_dialog = match dialog {
        KeyDialog::Menu {
            provider,
            name,
            has_key,
        } => match key.code {
            KeyCode::Esc => None,
            KeyCode::Enter | KeyCode::Char('1') => Some(KeyDialog::Entry {
                provider,
                name,
                secret: String::new(),
            }),
            KeyCode::Char('2') | KeyCode::Char('d') | KeyCode::Char('D') => {
                Some(KeyDialog::Delete { provider, name })
            }
            _ => Some(KeyDialog::Menu {
                provider,
                name,
                has_key,
            }),
        },
        KeyDialog::Entry {
            provider,
            name,
            mut secret,
        } => match key.code {
            KeyCode::Esc => None,
            KeyCode::Enter => {
                if secret.trim().is_empty() {
                    app.messages
                        .push("SYSTEM: API key was empty; nothing was saved.".into());
                } else if security::ApiKeyManager::save(&provider, secret.trim()).is_ok()
                    && security::ApiKeyManager::load(&provider)
                        .map(|saved| saved == secret.trim())
                        .unwrap_or(false)
                {
                    app.messages.push(format!(
                        "SYSTEM: {name} API key saved and verified in secure storage."
                    ));
                } else {
                    app.messages.push(format!(
                        "SYSTEM: Could not save or verify the {name} API key."
                    ));
                }
                secret.clear();
                None
            }
            KeyCode::Backspace => {
                secret.pop();
                Some(KeyDialog::Entry {
                    provider,
                    name,
                    secret,
                })
            }
            KeyCode::Char(ch)
                if !key.modifiers.contains(KeyModifiers::CONTROL) && !ch.is_control() =>
            {
                secret.push(ch);
                Some(KeyDialog::Entry {
                    provider,
                    name,
                    secret,
                })
            }
            _ => Some(KeyDialog::Entry {
                provider,
                name,
                secret,
            }),
        },
        KeyDialog::Delete { provider, name } => match key.code {
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => None,
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                if security::ApiKeyManager::delete(&provider).is_ok() {
                    app.messages.push(format!(
                        "SYSTEM: {name} API key deleted from secure storage."
                    ));
                } else {
                    app.messages
                        .push(format!("SYSTEM: Could not delete the {name} API key."));
                }
                None
            }
            _ => Some(KeyDialog::Delete { provider, name }),
        },
    };
    Ok(true)
}

fn run(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut App,
    provider_manager: &mut ProviderManager,
    runtime: &tokio::runtime::Runtime,
    settings: &Settings,
    storage: &Storage,
) -> Result<()> {
    app.providers = provider_manager
        .ids()
        .into_iter()
        .filter_map(|id| {
            provider_manager
                .get(&id)
                .ok()
                .map(|provider| (id, provider.name().to_string()))
        })
        .collect();
    app.refresh_sessions(storage)?;
    let mut last_sessions_refresh = Instant::now();
    let mut last_clock_refresh = Instant::now();

    while app.running {
        app.poll_provider(storage);
        app.active_provider = provider_manager.active_id().unwrap_or_default().to_string();
        if last_clock_refresh.elapsed() >= Duration::from_secs(1) {
            app.clock = current_local_time();
            last_clock_refresh = Instant::now();
        }
        if last_sessions_refresh.elapsed() >= Duration::from_secs(1) {
            app.refresh_sessions(storage)?;
            last_sessions_refresh = Instant::now();
        }
        terminal.draw(|frame| ui(frame, app))?;

        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Mouse(mouse) => {
                    let size = terminal.size()?;
                    if point_in_chat(
                        mouse.column,
                        mouse.row,
                        Rect::new(0, 0, size.width, size.height),
                    ) {
                        match mouse.kind {
                            MouseEventKind::ScrollUp => {
                                app.scroll = app.scroll.saturating_add(3).min(app.scroll_limit);
                            }
                            MouseEventKind::ScrollDown => {
                                app.scroll = app.scroll.saturating_sub(3);
                            }
                            _ => {}
                        }
                    }
                }
                Event::Paste(text) => {
                    if let Some(KeyDialog::Entry { secret, .. }) = app.key_dialog.as_mut() {
                        secret.push_str(text.trim());
                    } else {
                        app.insert_input(&text);
                    }
                }
                Event::Key(key) => {
                    if key.kind != KeyEventKind::Press {
                        continue;
                    }

                    if app.session_picker
                        || app.delete_session_id.is_some()
                        || app.key_dialog.is_some()
                    {
                        handle_modal_key(app, key, storage)?;
                        continue;
                    }

                    let is_key_manager_shortcut = key.modifiers.contains(KeyModifiers::CONTROL)
                        && matches!(key.code, KeyCode::Char('k' | 'K' | '\u{000b}'));
                    if is_key_manager_shortcut {
                        open_key_dialog(app);
                        continue;
                    }

                    if key.modifiers.contains(KeyModifiers::CONTROL) {
                        match key.code {
                            KeyCode::Char('c') => {
                                app.running = false;
                                continue;
                            }
                            KeyCode::Char('l') => {
                                if app.pending.is_some() {
                                    app.messages.push(
                                        "SYSTEM: Wait for the current provider request before clearing the chat."
                                            .into(),
                                    );
                                    continue;
                                }
                                app.messages.clear();
                                app.conversation.clear();
                                app.clear_input();
                                storage.clear_session(app.session_id)?;
                                app.messages.push("SYSTEM: Chat cleared.".into());
                                app.scroll = 0;
                                continue;
                            }
                            KeyCode::Char('n') => {
                                if app.pending.is_none() {
                                    app.session_id = storage.create_session()?;
                                    app.replace_conversation(Vec::new());
                                    app.messages.push("SYSTEM: Started a new chat.".into());
                                    app.refresh_sessions(storage)?;
                                    last_sessions_refresh = Instant::now();
                                } else {
                                    app.messages.push(
                                        "SYSTEM: Wait for the current provider request before starting a new chat."
                                            .into(),
                                    );
                                }
                                continue;
                            }
                            KeyCode::Char('o') => {
                                if app.pending.is_some() {
                                    app.messages.push("SYSTEM: Wait for the current response before opening another chat.".into());
                                    continue;
                                }
                                app.refresh_sessions(storage)?;
                                if !app.sessions.is_empty() {
                                    app.session_picker_index = app
                                        .sessions
                                        .iter()
                                        .position(|item| item.id == app.session_id)
                                        .unwrap_or(0);
                                    app.session_picker = true;
                                }
                                continue;
                            }
                            KeyCode::Char('d') => {
                                if app.pending.is_some() {
                                    app.messages.push("SYSTEM: Wait for the current response before deleting this chat.".into());
                                } else {
                                    app.delete_session_id = Some(app.session_id);
                                }
                                continue;
                            }
                            _ => continue,
                        }
                    }

                    if key.code == KeyCode::F(3)
                        && app.pending.is_none()
                        && !app.sessions.is_empty()
                    {
                        app.session_picker_index = app
                            .sessions
                            .iter()
                            .position(|session| session.id == app.session_id)
                            .unwrap_or(0);
                        app.session_picker = true;
                        continue;
                    }

                    if key.code == KeyCode::Tab && app.pending.is_none() {
                        cycle_provider(app, provider_manager, 1)?;
                        continue;
                    }

                    if key.code == KeyCode::BackTab && app.pending.is_none() {
                        cycle_provider(app, provider_manager, -1)?;
                        continue;
                    }

                    match key.code {
                        KeyCode::Esc => app.running = false,

                        KeyCode::Enter if key.modifiers.contains(KeyModifiers::SHIFT) => {
                            app.insert_input("\n");
                        }

                        KeyCode::Enter if app.pending.is_none() => {
                            app.send_to_provider(provider_manager, runtime, settings, storage)
                        }

                        KeyCode::Enter => {}

                        KeyCode::Backspace => app.backspace(),

                        KeyCode::Delete => app.delete(),

                        KeyCode::Left => app.move_cursor_left(),

                        KeyCode::Right => app.move_cursor_right(),

                        KeyCode::Home => app.move_cursor_home(),

                        KeyCode::End => app.move_cursor_end(),

                        KeyCode::Up => app.move_cursor_vertical(-1),

                        KeyCode::Down => app.move_cursor_vertical(1),

                        KeyCode::Char(c)
                            if !key.modifiers.contains(KeyModifiers::ALT) && !c.is_control() =>
                        {
                            app.insert_input(&c.to_string());
                        }

                        KeyCode::PageUp => {
                            app.scroll = app.scroll.saturating_add(3).min(app.scroll_limit);
                        }

                        KeyCode::PageDown => {
                            app.scroll = app.scroll.saturating_sub(3);
                        }

                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    app.cancel_pending();
    Ok(())
}

fn point_in_chat(x: u16, y: u16, area: Rect) -> bool {
    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(5),
            Constraint::Length(2),
        ])
        .split(area);
    let content = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(25), Constraint::Percentage(75)])
        .split(main_layout[1]);
    let chat = content[1];
    x >= chat.x
        && x < chat.x.saturating_add(chat.width)
        && y >= chat.y
        && y < chat.y.saturating_add(chat.height)
}

fn cycle_provider(
    app: &mut App,
    provider_manager: &mut ProviderManager,
    direction: isize,
) -> Result<()> {
    let ids = provider_manager.ids();
    if ids.is_empty() {
        return Ok(());
    }

    let current = ids
        .iter()
        .position(|id| Some(id.as_str()) == provider_manager.active_id())
        .unwrap_or(0);
    let next = if direction < 0 {
        (current + ids.len() - 1) % ids.len()
    } else {
        (current + 1) % ids.len()
    };
    let provider_id = &ids[next];
    provider_manager.set_active(provider_id)?;
    let name = provider_manager.get(provider_id)?.name().to_string();
    app.messages
        .push(format!("SYSTEM: Active provider: {name}."));
    app.scroll = 0;
    Ok(())
}

fn wrap_chat_messages(messages: &[String], width: u16) -> Vec<Line<'static>> {
    let width = usize::from(width.max(1));
    let mut lines = Vec::new();

    for message in messages {
        let style = if message.starts_with("YOU:") {
            Style::default().fg(Color::Green)
        } else if message.starts_with("SYSTEM:") {
            Style::default().fg(Color::DarkGray)
        } else {
            Style::default()
        };

        for paragraph in message.split('\n') {
            let mut line = String::new();
            let mut line_width = 0;
            for grapheme in paragraph.graphemes(true) {
                let grapheme_width = UnicodeWidthStr::width(grapheme);
                line.push_str(grapheme);
                line_width += grapheme_width;

                while line_width > width {
                    let whitespace_break = line
                        .grapheme_indices(true)
                        .filter(|(_, part)| part.chars().all(char::is_whitespace))
                        .map(|(index, _)| index)
                        .filter(|index| *index > 0)
                        .last();
                    let break_at = whitespace_break.or_else(|| {
                        line.grapheme_indices(true)
                            .last()
                            .map(|(index, _)| index)
                            .filter(|index| *index > 0)
                    });
                    let Some(break_at) = break_at else {
                        break;
                    };
                    let continuation = line.split_off(break_at);
                    lines.push(Line::from(Span::styled(std::mem::take(&mut line), style)));
                    line = continuation;
                    line_width = UnicodeWidthStr::width(line.as_str());
                }
            }
            lines.push(Line::from(Span::styled(line, style)));
        }
    }

    lines
}

struct TerminalSession {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    restored: bool,
}

impl TerminalSession {
    fn new() -> Result<Self> {
        enable_raw_mode()?;
        let mut terminal = match Terminal::new(CrosstermBackend::new(stdout())) {
            Ok(terminal) => terminal,
            Err(error) => {
                let _ = disable_raw_mode();
                return Err(error.into());
            }
        };
        if let Err(error) = execute!(
            terminal.backend_mut(),
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableBracketedPaste
        ) {
            let _ = disable_raw_mode();
            let _ = execute!(
                terminal.backend_mut(),
                DisableMouseCapture,
                DisableBracketedPaste,
                LeaveAlternateScreen
            );
            return Err(error.into());
        }
        Ok(Self {
            terminal,
            restored: false,
        })
    }

    fn restore(&mut self) -> Result<()> {
        if self.restored {
            return Ok(());
        }
        disable_raw_mode()?;
        execute!(
            self.terminal.backend_mut(),
            DisableMouseCapture,
            DisableBracketedPaste,
            LeaveAlternateScreen
        )?;
        self.terminal.show_cursor()?;
        self.restored = true;
        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        if !self.restored {
            let _ = disable_raw_mode();
            let _ = execute!(
                self.terminal.backend_mut(),
                DisableMouseCapture,
                DisableBracketedPaste,
                LeaveAlternateScreen
            );
            let _ = self.terminal.show_cursor();
        }
    }
}

fn main() -> Result<()> {
    if handle_key_command()? {
        return Ok(());
    }
    let settings = config::Settings::load_or_default("config.toml")?;
    let mut provider_manager = ProviderManager::new();
    provider_manager.register(GeminiProvider::new());
    provider_manager.register(providers::openai::provider());
    provider_manager.register(ClaudeProvider::new());
    provider_manager.register(providers::deepseek::provider());
    provider_manager.register(providers::kimi::provider());
    provider_manager.register(providers::grok::provider());
    provider_manager.set_active(&settings.default_provider)?;
    let initial_provider = settings.default_provider.clone();
    let runtime = tokio::runtime::Runtime::new()?;
    let storage = Storage::open_default()?;
    let session_id = match storage.latest_session_id()? {
        Some(id) => id,
        None => storage.create_session()?,
    };
    let conversation = storage.load_messages(session_id)?;

    let mut session = TerminalSession::new()?;
    let mut app = App::new(initial_provider, session_id, conversation);
    let result = run(
        &mut session.terminal,
        &mut app,
        &mut provider_manager,
        &runtime,
        &settings,
        &storage,
    );

    let restore_result = session.restore();
    result?;
    restore_result?;

    Ok(())
}
