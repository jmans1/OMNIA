use super::compatible::CompatibleProvider;

pub fn provider() -> CompatibleProvider {
    CompatibleProvider::new(
        "deepseek",
        "DeepSeek",
        "https://api.deepseek.com/chat/completions",
    )
}
