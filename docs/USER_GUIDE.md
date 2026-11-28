# OMNIA User Guide

OMNIA is a unified AI chat gateway that runs in your terminal. After installing a release, open a terminal and run `omnia`. To launch it from source, run `cargo run` in the project directory.

> OMNIA 0.1.0 is a chat and provider-routing release. It does not inspect or edit project files or run shell commands like Claude Code.

## First use

1. Start OMNIA.
2. Press `Tab` to select a provider.
3. Press `Ctrl+K` to manage that provider's API key:
   - Press `Enter` or `1` to enter a new key or replace the current one.
   - Typed and pasted keys are masked in the terminal.
   - The key is stored in your operating system's credential manager, not in the config file or chat history.
4. Type a message and press `Enter` to send it. Use `Shift+Enter` to add a line.

Supported provider IDs are `gemini`, `openai`, `claude`, `deepseek`, `kimi`, and `grok`. API access, model availability, pricing, and usage limits depend on your provider account. OpenAI API access and billing are separate from a ChatGPT subscription.

## Change or delete an API key

Press `Ctrl+K` to open the active provider's key menu:

- `1` or `Enter`: enter or replace the key.
- `D` (or `2`), then `Y` at the confirmation screen: delete the key from secure storage.
- `Esc`: close the menu or cancel.

You can also manage keys from a terminal:

```sh
omnia key set gemini
omnia key check gemini
omnia key delete gemini
```

Never put API keys in source files, terminal logs, issues, or chat messages. If a key is exposed, revoke it in the provider's developer console and create a replacement.

## Chats and provider controls

| Key | Action |
| --- | --- |
| `Enter` | Send a message |
| `Shift+Enter` | Add a line to the message |
| `Tab` / `Shift+Tab` | Switch the active provider |
| `Ctrl+N` | Start a new chat |
| `Ctrl+O` / `F3` | Open the chat picker |
| `D` in the chat picker, then `Y` | Delete the selected chat |
| `Ctrl+D`, then `Y` | Delete the current chat |
| `Ctrl+L` | Clear messages in the current chat |
| `Ctrl+K` | Manage the active provider's API key |
| `PageUp` / `PageDown` or mouse wheel | Scroll through chat history |
| `Esc` / `Ctrl+C` | Quit |

In the chat picker, use the arrow keys to select a chat and `Enter` to open it. Press `D` to begin deletion; confirm with `Y` or cancel with `Esc`.

## Provider and context settings

Edit `config.toml` next to the installed executable to set `default_provider`, `default_model`, `[provider_models]`, `fallback_providers`, and `context_window_messages`. When running from source, OMNIA reads `config.toml` from the project directory.

Fallback is disabled by default. Adding providers to `fallback_providers` can send a prompt to another provider if a request fails, and may incur additional usage charges.

## Data and privacy

- Chats are stored in a local SQLite database. OMNIA does not encrypt this database.
- API keys are stored in the operating system's credential manager.
- Prompts and conversation context are sent to the selected AI provider and are subject to that provider's API terms.
- OMNIA 0.1.0 does not include a REST API or web dashboard.
