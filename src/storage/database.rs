use std::{fs, path::PathBuf};

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};

use crate::providers::{ChatMessage, MessageRole};

#[derive(Debug, Clone)]
pub struct SessionSummary {
    pub id: i64,
    pub title: String,
    pub updated_at: String,
}

pub struct Storage {
    connection: Connection,
}

impl Storage {
    pub fn open_default() -> Result<Self> {
        let path = default_database_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("Could not create OMNIA data directory")?;
        }
        Self::open(path)
    }

    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let connection = Connection::open(path.into()).context("Could not open OMNIA database")?;
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS sessions (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title TEXT NOT NULL DEFAULT 'New session',
                 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                 updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
             );
             CREATE TABLE IF NOT EXISTS messages (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 session_id INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                 role TEXT NOT NULL CHECK(role IN ('system', 'user', 'assistant')),
                 content TEXT NOT NULL,
                 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
             );
             CREATE INDEX IF NOT EXISTS messages_session_id_id ON messages(session_id, id);
             PRAGMA user_version = 1;",
        )?;
        Ok(Self { connection })
    }

    pub fn create_session(&self) -> Result<i64> {
        self.connection
            .execute("INSERT INTO sessions DEFAULT VALUES", [])?;
        Ok(self.connection.last_insert_rowid())
    }

    pub fn latest_session_id(&self) -> Result<Option<i64>> {
        self.connection
            .query_row(
                "SELECT id FROM sessions ORDER BY updated_at DESC, id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .context("Could not read latest chat session")
    }

    pub fn list_sessions(&self, limit: usize) -> Result<Vec<SessionSummary>> {
        let mut statement = self.connection.prepare(
            "SELECT id, title, updated_at FROM sessions ORDER BY updated_at DESC, id DESC LIMIT ?1",
        )?;
        let sessions = statement
            .query_map([limit as i64], |row| {
                Ok(SessionSummary {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    updated_at: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(sessions)
    }

    pub fn load_messages(&self, session_id: i64) -> Result<Vec<ChatMessage>> {
        let mut statement = self
            .connection
            .prepare("SELECT role, content FROM messages WHERE session_id = ?1 ORDER BY id ASC")?;
        let messages = statement
            .query_map([session_id], |row| {
                let role: String = row.get(0)?;
                let role = match role.as_str() {
                    "system" => MessageRole::System,
                    "user" => MessageRole::User,
                    "assistant" => MessageRole::Assistant,
                    _ => return Err(rusqlite::Error::InvalidQuery),
                };
                Ok(ChatMessage {
                    role,
                    content: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(messages)
    }

    pub fn append_message(&self, session_id: i64, message: &ChatMessage) -> Result<()> {
        let role = match message.role {
            MessageRole::System => "system",
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
        };
        self.connection.execute(
            "INSERT INTO messages(session_id, role, content) VALUES (?1, ?2, ?3)",
            params![session_id, role, message.content],
        )?;

        if role == "user" {
            let title = message.content.chars().take(48).collect::<String>();
            self.connection.execute(
                "UPDATE sessions SET title = CASE WHEN title = 'New session' THEN ?1 ELSE title END,
                 updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                params![title, session_id],
            )?;
        } else {
            self.connection.execute(
                "UPDATE sessions SET updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
                [session_id],
            )?;
        }
        Ok(())
    }

    pub fn clear_session(&self, session_id: i64) -> Result<()> {
        self.connection
            .execute("DELETE FROM messages WHERE session_id = ?1", [session_id])?;
        self.connection.execute(
            "UPDATE sessions SET title = 'New session', updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [session_id],
        )?;
        Ok(())
    }

    pub fn delete_session(&self, session_id: i64) -> Result<()> {
        self.connection
            .execute("DELETE FROM sessions WHERE id = ?1", [session_id])?;
        Ok(())
    }
}

fn default_database_path() -> Result<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or(std::env::current_dir()?.join(".omnia-data"));

    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or(std::env::current_dir()?.join(".omnia-data"));

    Ok(base.join("OMNIA").join("omnia.sqlite3"))
}
