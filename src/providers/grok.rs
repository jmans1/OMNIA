use super::responses::ResponsesProvider;

pub fn provider() -> ResponsesProvider {
    ResponsesProvider::new("grok", "Grok (xAI)", "https://api.x.ai/v1/responses")
}
