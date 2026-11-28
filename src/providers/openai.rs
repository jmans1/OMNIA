use super::responses::ResponsesProvider;

pub fn provider() -> ResponsesProvider {
    ResponsesProvider::new(
        "openai",
        "OpenAI (ChatGPT API)",
        "https://api.openai.com/v1/responses",
    )
}
