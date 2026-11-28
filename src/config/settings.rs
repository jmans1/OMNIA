use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub app_name: String,
    pub version: String,
    pub default_provider: String,
    pub default_model: String,
    pub provider_models: HashMap<String, String>,
    pub fallback_providers: Vec<String>,
    pub context_window_messages: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            app_name: "OMNIA".to_string(),
            version: "0.1.0".to_string(),
            default_provider: "gemini".to_string(),
            default_model: "gemini-3.5-flash-lite".to_string(),
            provider_models: HashMap::from([
                ("gemini".to_string(), "gemini-3.5-flash-lite".to_string()),
                ("openai".to_string(), "gpt-6-luna".to_string()),
                ("claude".to_string(), "claude-sonnet-5".to_string()),
                ("deepseek".to_string(), "deepseek-flash".to_string()),
                ("kimi".to_string(), "kimi-k3.1-pro".to_string()),
                ("grok".to_string(), "grok-4.7".to_string()),
            ]),
            fallback_providers: Vec::new(),
            context_window_messages: 12,
        }
    }
}

impl Settings {
    pub fn model_for(&self, provider: &str) -> &str {
        self.provider_models
            .get(provider)
            .map(String::as_str)
            .unwrap_or(&self.default_model)
    }

    pub fn load_or_default(path: &str) -> Result<Self> {
        if let Some(executable_config) = std::env::current_exe()
            .ok()
            .and_then(|executable| executable.parent().map(|parent| parent.join(path)))
        {
            match fs::read_to_string(&executable_config) {
                Ok(content) => return Ok(toml::from_str(&content)?),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }

        let working_directory_config = Path::new(path);
        match fs::read_to_string(working_directory_config) {
            Ok(content) => Ok(toml::from_str(&content)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }
}
