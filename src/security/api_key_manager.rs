use anyhow::{bail, Context, Result};
use keyring::Entry;

pub struct ApiKeyManager;

impl ApiKeyManager {
    pub fn save(provider: &str, api_key: &str) -> Result<()> {
        let provider = normalize_provider(provider)?;
        let entry =
            Entry::new("OMNIA", &provider).context("Could not access credential storage")?;

        entry
            .set_password(api_key)
            .context("Could not save API key")?;

        Ok(())
    }

    pub fn load(provider: &str) -> Result<String> {
        let provider = normalize_provider(provider)?;
        let entry =
            Entry::new("OMNIA", &provider).context("Could not access credential storage")?;

        match entry.get_password() {
            Ok(api_key) => Ok(api_key),
            Err(current_error) => {
                // Older CLI invocations may have passed a trailing PowerShell `\` as part of the
                // provider name. Migrate that credential to the canonical provider id on read.
                let legacy_provider = format!("{provider}\\");
                let legacy_entry = Entry::new("OMNIA", &legacy_provider)
                    .context("Could not access credential storage")?;
                match legacy_entry.get_password() {
                    Ok(api_key) => {
                        entry
                            .set_password(&api_key)
                            .context("Could not migrate API key to its canonical provider id")?;
                        let _ = legacy_entry.delete_credential();
                        Ok(api_key)
                    }
                    Err(_) => Err(current_error).context("Could not retrieve API key"),
                }
            }
        }
    }

    pub fn delete(provider: &str) -> Result<()> {
        let provider = normalize_provider(provider)?;
        let entry =
            Entry::new("OMNIA", &provider).context("Could not access credential storage")?;
        let legacy_entry = Entry::new("OMNIA", &format!("{provider}\\"))
            .context("Could not access credential storage")?;
        for entry in [&entry, &legacy_entry] {
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => {}
                Err(error) => {
                    return Err(error).context("Could not delete API key from secure storage");
                }
            }
        }
        Ok(())
    }
}

fn normalize_provider(provider: &str) -> Result<String> {
    let provider = provider.trim_end_matches(|character| matches!(character, '\\' | '/'));
    if provider.is_empty()
        || !provider
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
    {
        bail!("Invalid provider id for credential storage");
    }
    Ok(provider.to_string())
}
