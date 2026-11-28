use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::security::ApiKeyManager;

use super::traits::{AIProvider, ChatRequest, ChatResponse, MessageRole};

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2023-06-01";

pub struct ClaudeProvider {
    client: reqwest::Client,
}

impl ClaudeProvider {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .expect("valid default HTTP client configuration"),
        }
    }
}

#[derive(Serialize)]
struct MessageRequest {
    model: String,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    messages: Vec<Message>,
}

#[derive(Serialize)]
struct Message {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct MessageResponse {
    content: Vec<ContentBlock>,
}

#[derive(Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

#[async_trait]
impl AIProvider for ClaudeProvider {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn name(&self) -> &'static str {
        "Anthropic Claude"
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse> {
        if !valid_model_name(&request.model) {
            bail!("Invalid Claude model name in configuration");
        }
        let api_key = ApiKeyManager::load(self.id()).context(
            "Claude API key is missing. Run `omnia key set claude` to store one securely.",
        )?;

        let mut system_messages = Vec::new();
        let mut messages = Vec::new();
        for message in request.messages {
            match message.role {
                MessageRole::System => system_messages.push(message.content),
                MessageRole::User => messages.push(Message {
                    role: "user",
                    content: message.content,
                }),
                MessageRole::Assistant => messages.push(Message {
                    role: "assistant",
                    content: message.content,
                }),
            }
        }
        if messages.is_empty() {
            bail!("Claude request has no user or assistant messages");
        }

        let body = MessageRequest {
            model: request.model.clone(),
            max_tokens: 4096,
            system: (!system_messages.is_empty()).then(|| system_messages.join("\n\n")),
            messages,
        };
        let response = self
            .client
            .post(API_URL)
            .header("x-api-key", api_key)
            .header("anthropic-version", API_VERSION)
            .json(&body)
            .send()
            .await
            .context("Claude request failed; check your network connection")?;
        if !response.status().is_success() {
            bail!("Claude API returned HTTP {}", response.status());
        }

        let response: MessageResponse = response
            .json()
            .await
            .context("Claude returned an unreadable response")?;
        let content = response
            .content
            .into_iter()
            .filter(|block| block.kind == "text")
            .filter_map(|block| block.text)
            .collect::<Vec<_>>()
            .join("");
        if content.is_empty() {
            bail!("Claude returned no text");
        }

        Ok(ChatResponse {
            content,
            model: request.model,
            provider: self.id().to_string(),
        })
    }
}

fn valid_model_name(model: &str) -> bool {
    !model.is_empty()
        && model.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '/')
        })
}
