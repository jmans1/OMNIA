# OMNIA

OMNIA is a Rust-based unified AI gateway with a Ratatui and Crossterm terminal chat interface. It supports multiple provider APIs, local SQLite chat history, operating-system API-key storage, and configurable sequential fallback.

> OMNIA 0.1.0 is a terminal chat gateway. It does not yet inspect or edit project files or run shell commands like a coding agent.

- [Download and installation guide (Turkish)](docs/INDIRME_KURULUM.md)
- [Download and installation guide (English)](docs/INSTALLATION.md)
- [User guide (Turkish)](docs/KULLANIM.md)
- [User guide (English)](docs/USER_GUIDE.md)
- [Coding-agent architecture proposal](docs/KOD_AJANI_TASARIMI.md)

## Features

- Google Gemini, OpenAI, Anthropic Claude, DeepSeek, Moonshot Kimi, and xAI Grok providers.
- Switch providers with `Tab` / `Shift+Tab`.
- Optional sequential fallback. It is disabled by default; enabling it can send prompts to additional provider accounts and may incur usage charges.
- Local SQLite conversations with configurable recent-message context.
- API keys stored through the operating-system credential manager.
- REST API and web dashboard are not included in this release.

## Requirements

- Recent stable Rust and Cargo when building from source.
- A Crossterm-compatible terminal at least 60 columns wide and 13 rows tall.
- A valid API key and account access for the provider you use.
- On Linux, an available Secret Service credential store for secure API-key storage.

## Run

After installing a GitHub release, launch OMNIA from a terminal:

```powershell
omnia
```

To run from source, start it in the project directory:

```powershell
cargo run
```

The checked-in `config.toml` selects Gemini by default. Installed releases read `config.toml` next to the executable; source runs read it from the project directory. Set `default_provider`, `default_model`, `[provider_models]`, `fallback_providers`, and `context_window_messages` there. Use model IDs that your provider account currently supports. OMNIA only sends fallback requests to providers listed in `fallback_providers`.

Pushing a `v*` tag (such as `v0.1.0`) starts the release workflow. Once all platform builds pass, it publishes the ZIP/TAR installers and SHA-256 checksums in a GitHub Release. See the [download guide](docs/INDIRME_KURULUM.md) for repository setup and release steps.

## API keys

Press `Ctrl+K` in the TUI to manage the active provider's key. Enter/1 sets or replaces it; D/2 then Y deletes it. Typed and pasted keys are masked. Keys are not saved in the project config or chat database.

```powershell
omnia key set gemini
omnia key check gemini
omnia key delete gemini
```

Provider IDs are `gemini`, `openai`, `claude`, `deepseek`, `kimi`, and `grok`. Do not put keys in source files, issues, messages, or logs. Revoke an exposed key in the provider console and create a replacement. OpenAI API access and billing are separate from a ChatGPT subscription.

## TUI controls

| Key | Action |
| --- | --- |
| `Enter` | Send message |
| `Shift+Enter` | Add a line to the message |
| `Tab` / `Shift+Tab` | Switch provider |
| `Ctrl+N` | Start a new chat |
| `Ctrl+O` / `F3` | Open the chat picker |
| `D` in the picker, then `Y` | Delete the selected chat |
| `Ctrl+D`, then `Y` | Delete the current chat |
| `Ctrl+K` | Manage the active provider's API key |
| `Ctrl+L` | Clear the current chat's messages |
| `PageUp` / `PageDown` or mouse wheel | Scroll chat history |
| `Esc` / `Ctrl+C` | Quit |

Chat history is stored in a local SQLite database and is not encrypted by OMNIA. Prompts and conversation context go to the selected provider under that provider's API terms.

## Development

```powershell
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
```

See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), [CHANGELOG.md](CHANGELOG.md), and [LICENSE](LICENSE).
