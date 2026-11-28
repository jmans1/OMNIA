# Security

## Reporting a vulnerability

Do not post API keys, access tokens, private prompts, or sensitive vulnerability details in a public issue. Use GitHub's private vulnerability reporting for this repository if it is enabled. Otherwise, contact the repository maintainers through a private channel listed on the repository profile. Include a short description, impact, affected version, and reproduction steps that do not contain real credentials.

## API keys

OMNIA stores provider keys using the operating system credential manager. Never commit credentials or include them in bug reports. If a key is exposed, revoke it in the provider's developer console and replace it. Chat history is stored locally in SQLite and is not encrypted by OMNIA.
