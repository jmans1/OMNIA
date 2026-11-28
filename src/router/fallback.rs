use std::{collections::HashSet, sync::Arc};

use anyhow::{anyhow, Result};

use crate::{
    config::Settings,
    providers::{
        traits::{AIProvider, ChatMessage, ChatRequest, ChatResponse},
        ProviderManager,
    },
};

pub struct ProviderAttempt {
    pub name: String,
    pub model: String,
    pub provider: Arc<dyn AIProvider>,
}

#[derive(Debug, Clone)]
pub struct ProviderFailure {
    pub provider: String,
    pub reason: String,
}

pub struct RoutingOutcome {
    pub response: Option<ChatResponse>,
    pub failures: Vec<ProviderFailure>,
}

pub struct Router;

impl Router {
    pub fn build_attempts(
        manager: &ProviderManager,
        settings: &Settings,
    ) -> Result<Vec<ProviderAttempt>> {
        let primary = manager
            .active_id()
            .ok_or_else(|| anyhow!("No active provider selected"))?;
        let mut ids = vec![primary.to_string()];
        ids.extend(settings.fallback_providers.iter().cloned());

        let mut seen = HashSet::new();
        let mut attempts = Vec::new();
        for id in ids {
            if !seen.insert(id.clone()) {
                continue;
            }
            if let Ok(provider) = manager.get(&id) {
                attempts.push(ProviderAttempt {
                    name: provider.name().to_string(),
                    model: settings.model_for(&id).to_string(),
                    provider,
                });
            }
        }
        if attempts.is_empty() {
            return Err(anyhow!("No configured provider is available"));
        }
        Ok(attempts)
    }

    pub async fn chat(
        attempts: Vec<ProviderAttempt>,
        messages: Vec<ChatMessage>,
    ) -> RoutingOutcome {
        let mut failures = Vec::new();
        for attempt in attempts {
            let request = ChatRequest {
                model: attempt.model,
                messages: messages.clone(),
            };
            match attempt.provider.chat(request).await {
                Ok(response) => {
                    return RoutingOutcome {
                        response: Some(response),
                        failures,
                    };
                }
                Err(error) => failures.push(ProviderFailure {
                    provider: attempt.name,
                    reason: format!("{error:#}"),
                }),
            }
        }
        RoutingOutcome {
            response: None,
            failures,
        }
    }
}
