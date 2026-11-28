use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::security::ApiKeyManager;

use super::traits::{AIProvider, ChatRequest, ChatResponse, MessageRole};

const API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models";

pub struct GeminiProvider {
    client: reqwest::Client,
}

impl GeminiProvider {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(90))
                .build()
                .expect("valid default HTTP client configuration"),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GenerateContentRequest {
    contents: Vec<GeminiContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system_instruction: Option<GeminiContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation_config: Option<GenerationConfig>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GenerationConfig {
    thinking_config: ThinkingConfig,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThinkingConfig {
    thinking_level: &'static str,
}

#[derive(Serialize)]
struct GeminiContent {
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<&'static str>,
    parts: Vec<GeminiPart>,
}

#[derive(Serialize)]
struct GeminiPart {
    text: String,
}

#[derive(Deserialize)]
struct GenerateContentResponse {
    candidates: Option<Vec<Candidate>>,
}

#[derive(Deserialize)]
struct Candidate {
    content: Option<CandidateContent>,
}

#[derive(Deserialize)]
struct CandidateContent {
    parts: Option<Vec<CandidatePart>>,
}

#[derive(Deserialize)]
struct CandidatePart {
    text: Option<String>,
}

#[async_trait]
impl AIProvider for GeminiProvider {
    fn id(&self) -> &'static str {
        "gemini"
    }

    fn name(&self) -> &'static str {
        "Google Gemini"
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse> {
        if request.model.is_empty()
            || !request
                .model
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            bail!("Invalid Gemini model name in configuration");
        }

        let api_key = ApiKeyManager::load(self.id()).context(
            "Gemini API key is missing. Run `omnia key set gemini` to store one securely.",
        )?;

        let mut contents = Vec::new();
        let mut system_parts = Vec::new();
        for message in request.messages {
            let role = match message.role {
                MessageRole::System => {
                    system_parts.push(GeminiPart {
                        text: message.content,
                    });
                    continue;
                }
                MessageRole::User => "user",
                MessageRole::Assistant => "model",
            };
            contents.push(GeminiContent {
                role: Some(role),
                parts: vec![GeminiPart {
                    text: message.content,
                }],
            });
        }
        if contents.is_empty() {
            bail!("Gemini request has no user or assistant messages");
        }

        let body = GenerateContentRequest {
            contents,
            system_instruction: (!system_parts.is_empty()).then_some(GeminiContent {
                role: None,
                parts: system_parts,
            }),
            generation_config: (request.model == "gemini-3.5-flash-lite").then_some(
                GenerationConfig {
                    thinking_config: ThinkingConfig {
                        thinking_level: "minimal",
                    },
                },
            ),
        };
        let url = format!("{API_BASE}/{}:generateContent", request.model);
        let mut retries = 0_u32;
        let response = loop {
            let response = self
                .client
                .post(&url)
                .header("x-goog-api-key", &api_key)
                .json(&body)
                .send()
                .await
                .context("Gemini request failed; check your network connection")?;

            if response.status() == reqwest::StatusCode::SERVICE_UNAVAILABLE && retries < 3 {
                let delay = retry_delay(retries);
                retries += 1;
                tokio::time::sleep(delay).await;
                continue;
            }

            if !response.status().is_success() {
                // Avoid displaying response bodies, which can contain provider diagnostics.
                bail!(
                    "Gemini API returned HTTP {} after {} attempt(s)",
                    response.status(),
                    retries + 1
                );
            }
            break response;
        };

        let response: GenerateContentResponse = response
            .json()
            .await
            .context("Gemini returned an unreadable response")?;
        let text = response
            .candidates
            .and_then(|mut candidates| candidates.drain(..).next())
            .and_then(|candidate| candidate.content)
            .and_then(|content| content.parts)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|part| part.text)
            .collect::<Vec<_>>()
            .join("");
        if text.is_empty() {
            bail!("Gemini returned no text; the prompt may have been blocked");
        }

        Ok(ChatResponse {
            content: text,
            model: request.model,
            provider: self.id().to_string(),
        })
    }
}

fn retry_delay(retry: u32) -> std::time::Duration {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    let base_ms = 500_u64.saturating_mul(1_u64 << retry);
    let jitter_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_millis() as u64
        % 250;
    Duration::from_millis(base_ms + jitter_ms)
}
