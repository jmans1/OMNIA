# Contributing

Contributions are welcome. Please open an issue to discuss larger changes before starting them.

## Before opening a pull request

1. Keep changes focused and preserve the existing provider and storage interfaces unless the change requires otherwise.
2. Never include API keys, access tokens, private chat data, or personal configuration in source, screenshots, logs, or commits.
3. Keep provider behavior aligned with that provider's official API documentation and terms. Do not add real network calls to routine local checks.
4. Format and compile the project:

   ```powershell
   cargo fmt --all -- --check
   cargo check --locked
   ```

5. Describe what changed and how it was checked. Note any provider account or platform requirements.

## Reporting bugs

Include your operating system, Rust version (`rustc --version`), steps to reproduce, and relevant error text. Remove API keys, authorization headers, private prompts, and other personal data before sharing logs.
