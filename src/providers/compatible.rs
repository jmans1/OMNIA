use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::security::ApiKeyManager;

use super::traits::{AIProvider, ChatRequest, ChatResponse, MessageRole};

/// Provider transport for services that implement OpenAI's chat-completions format.
pub struct CompatibleProvider {
    id: &'static str,
    name: &'static str,
    endpoint: &'static str,
    client: reqwest::Client,
}

impl CompatibleProvider {
    pub fn new(id: &'static str, name: &'static str, endpoint: &'static str) -> Self {
        Self {
            id,
            name,
            endpoint,
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .expect("valid default HTTP client configuration"),
        }
    }
}

#[derive(Serialize)]
struct CompletionRequest {
    model: String,
    messages: Vec<CompletionMessage>,
}

#[derive(Serialize)]
struct CompletionMessage {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct CompletionResponse {
    choices: Vec<CompletionChoice>,
}

#[derive(Deserialize)]
struct CompletionChoice {
    message: CompletionAnswer,
}

#[derive(Deserialize)]
struct CompletionAnswer {
    content: Option<String>,
}

#[async_trait]
impl AIProvider for CompatibleProvider {
    fn id(&self) -> &'static str {
        self.id
    }

    fn name(&self) -> &'static str {
        self.name
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse> {
        if !valid_model_name(&request.model) {
            bail!("Invalid {} model name in configuration", self.name);
        }

        let api_key = ApiKeyManager::load(self.id).with_context(|| {
            format!(
                "{} API key is missing. Run `omnia key set {}` to store one securely.",
                self.name, self.id
            )
        })?;

        let messages = request
            .messages
            .into_iter()
            .map(|message| CompletionMessage {
                role: match message.role {
                    MessageRole::System => "system",
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                },
                content: message.content,
            })
            .collect();
        let body = CompletionRequest {
            model: request.model.clone(),
            messages,
        };

        let response = self
            .client
            .post(self.endpoint)
            .bearer_auth(api_key)
            .json(&body)
            .send()
            .await
            .with_context(|| {
                format!(
                    "{} request failed; check your network connection",
                    self.name
                )
            })?;
        if !response.status().is_success() {
            let status = response.status();
            if self.id == "kimi" && status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                let retry_after = response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok())
                    .filter(|value| value.chars().all(|character| character.is_ascii_digit()))
                    .map(str::to_string);
                let diagnostic = response
                    .json::<serde_json::Value>()
                    .await
                    .ok()
                    .and_then(|body| {
                        let error = body.get("error").unwrap_or(&body);
                        error
                            .get("code")
                            .and_then(serde_json::Value::as_str)
                            .or_else(|| error.get("type").and_then(serde_json::Value::as_str))
                            .filter(|code| {
                                !code.is_empty()
                                    && code.len() <= 64
                                    && code.chars().all(|character| {
                                        character.is_ascii_alphanumeric()
                                            || matches!(character, '_' | '-')
                                    })
                            })
                            .map(str::to_string)
                    });
                if let Some(seconds) = retry_after {
                    bail!(
                        "Kimi API returned HTTP 429{}; wait at least {seconds} seconds before retrying. Check Kimi API rate limits and account usage/balance.",
                        diagnostic
                            .map(|code| format!(" ({code})"))
                            .unwrap_or_default()
                    );
                }
                bail!(
                    "Kimi API returned HTTP 429{}. This may be a request/token rate limit or an account usage/balance limit. Check Kimi Open Platform usage and limits, then retry later.",
                    diagnostic
                        .map(|code| format!(" ({code})"))
                        .unwrap_or_default()
                );
            }
            bail!("{} API returned HTTP {status}", self.name);
        }

        let response: CompletionResponse = response
            .json()
            .await
            .with_context(|| format!("{} returned an unreadable response", self.name))?;
        let content = response
            .choices
            .into_iter()
            .next()
            .and_then(|choice| choice.message.content)
            .filter(|content| !content.is_empty())
            .ok_or_else(|| anyhow::anyhow!("{} returned no text", self.name))?;

        Ok(ChatResponse {
            content,
            model: request.model,
            provider: self.id.to_string(),
        })
    }
}

fn valid_model_name(model: &str) -> bool {
    !model.is_empty()
        && model.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '/')
        })
}
