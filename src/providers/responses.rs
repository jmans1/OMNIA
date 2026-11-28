use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::security::ApiKeyManager;

use super::traits::{AIProvider, ChatRequest, ChatResponse, MessageRole};

/// Provider transport for services implementing the OpenAI Responses API format.
pub struct ResponsesProvider {
    id: &'static str,
    name: &'static str,
    endpoint: &'static str,
    client: reqwest::Client,
}

impl ResponsesProvider {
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
struct ResponsesRequest {
    model: String,
    input: Vec<InputMessage>,
}

#[derive(Serialize)]
struct InputMessage {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct ResponsesResponse {
    output_text: Option<String>,
    output: Option<Vec<OutputItem>>,
}

#[derive(Deserialize)]
struct OutputItem {
    content: Option<Vec<OutputBlock>>,
}

#[derive(Deserialize)]
struct OutputBlock {
    text: Option<String>,
}

#[derive(Deserialize)]
struct ApiErrorEnvelope {
    error: Option<ApiError>,
}

#[derive(Deserialize)]
struct ApiError {
    code: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[async_trait]
impl AIProvider for ResponsesProvider {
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

        let input = request
            .messages
            .into_iter()
            .map(|message| InputMessage {
                role: match message.role {
                    MessageRole::System => "system",
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                },
                content: message.content,
            })
            .collect();
        let body = ResponsesRequest {
            model: request.model.clone(),
            input,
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
        let response = self.ensure_success(response).await?;

        let response: ResponsesResponse = response
            .json()
            .await
            .with_context(|| format!("{} returned an unreadable response", self.name))?;
        let content = response.output_text.unwrap_or_else(|| {
            response
                .output
                .unwrap_or_default()
                .into_iter()
                .flat_map(|item| item.content.unwrap_or_default())
                .filter_map(|block| block.text)
                .collect::<Vec<_>>()
                .join("")
        });
        if content.is_empty() {
            bail!("{} returned no text", self.name);
        }

        Ok(ChatResponse {
            content,
            model: request.model,
            provider: self.id.to_string(),
        })
    }
}

impl ResponsesProvider {
    async fn ensure_success(&self, response: reqwest::Response) -> Result<reqwest::Response> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        if self.id == "grok" && status == reqwest::StatusCode::BAD_REQUEST {
            let details = response
                .json::<serde_json::Value>()
                .await
                .ok()
                .map(|body| {
                    let error = body.get("error").unwrap_or(&body);
                    let code = error
                        .get("code")
                        .and_then(serde_json::Value::as_str)
                        .or_else(|| body.get("code").and_then(serde_json::Value::as_str));
                    let parameter = error
                        .get("param")
                        .and_then(serde_json::Value::as_str)
                        .or_else(|| body.get("param").and_then(serde_json::Value::as_str));
                    [code, parameter]
                        .into_iter()
                        .flatten()
                        .filter(|value| {
                            !value.is_empty()
                                && value.len() <= 64
                                && value.chars().all(|character| {
                                    character.is_ascii_alphanumeric()
                                        || matches!(character, '_' | '-' | '.')
                                })
                        })
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .filter(|parts| !parts.is_empty())
                .map(|parts| format!(" ({})", parts.join(", ")))
                .unwrap_or_default();
            bail!(
                "Grok API returned HTTP 400{details}. xAI says this can mean an invalid request argument or API key. Check the model and use an API key created in xAI Console."
            );
        }
        if self.id != "openai" || status != reqwest::StatusCode::TOO_MANY_REQUESTS {
            bail!("{} API returned HTTP {status}", self.name);
        }

        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .filter(|value| value.chars().all(|character| character.is_ascii_digit()))
            .map(str::to_string);
        let error = response
            .json::<ApiErrorEnvelope>()
            .await
            .ok()
            .and_then(|envelope| envelope.error);
        let code = error
            .as_ref()
            .and_then(|error| error.code.as_deref().or(error.kind.as_deref()))
            .filter(|code| {
                !code.is_empty()
                    && code.len() <= 64
                    && code.chars().all(|character| {
                        character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
                    })
            });

        match code {
            Some(
                "insufficient_quota"
                | "credit_balance_exhausted"
                | "organization_usage_limit_exceeded"
                | "organization_spend_limit_exceeded"
                | "project_spend_limit_exceeded",
            ) => bail!(
                "OpenAI API 429 ({}) means its API credit, usage, or spend limit was reached. Check the API project's usage and limits; retrying will not clear an account limit.",
                code.unwrap()
            ),
            Some("rate_limit_exceeded") => {
                if let Some(seconds) = retry_after {
                    bail!(
                        "OpenAI API 429 (rate_limit_exceeded): request/token rate limit. Wait at least {seconds} seconds, then retry; reduce request bursts or conversation size if it repeats."
                    );
                }
                bail!(
                    "OpenAI API 429 (rate_limit_exceeded): request/token rate limit. Wait briefly, then retry; reduce request bursts or conversation size if it repeats."
                );
            }
            Some(code) => bail!(
                "OpenAI API returned HTTP 429 ({code}). Check the OpenAI API project's usage, billing, and rate limits."
            ),
            None => bail!(
                "OpenAI API returned HTTP 429. This can mean a temporary request/token rate limit or an API credit, usage, or spend limit. Check the API project's usage and limits."
            ),
        }
    }
}

fn valid_model_name(model: &str) -> bool {
    !model.is_empty()
        && model.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '/')
        })
}
