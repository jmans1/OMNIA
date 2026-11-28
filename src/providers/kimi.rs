use super::compatible::CompatibleProvider;

pub fn provider() -> CompatibleProvider {
    CompatibleProvider::new(
        "kimi",
        "Kimi (Moonshot AI)",
        "https://api.moonshot.ai/v1/chat/completions",
    )
}
