use std::{collections::HashMap, sync::Arc};

use anyhow::{bail, Result};

use super::traits::AIProvider;

#[derive(Default)]
pub struct ProviderManager {
    providers: HashMap<String, Arc<dyn AIProvider>>,
    active_provider: Option<String>,
}

impl ProviderManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<P>(&mut self, provider: P)
    where
        P: AIProvider + 'static,
    {
        let id = provider.id().to_string();
        self.providers.insert(id, Arc::new(provider));
    }

    pub fn get(&self, id: &str) -> Result<Arc<dyn AIProvider>> {
        match self.providers.get(id) {
            Some(provider) => Ok(Arc::clone(provider)),
            None => bail!("Provider not found: {}", id),
        }
    }

    pub fn set_active(&mut self, id: &str) -> Result<()> {
        if !self.providers.contains_key(id) {
            bail!("Provider not found: {}", id);
        }

        self.active_provider = Some(id.to_string());
        Ok(())
    }

    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.providers.keys().cloned().collect();
        ids.sort();
        ids
    }

    pub fn active_id(&self) -> Option<&str> {
        self.active_provider.as_deref()
    }
}
