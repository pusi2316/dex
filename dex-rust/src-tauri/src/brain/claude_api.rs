use serde::{Deserialize, Serialize};
use std::env;

#[derive(Serialize, Deserialize, Clone)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn user(content: impl Into<String>) -> Self {
        Message {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Message {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }
}

#[derive(Serialize)]
struct ApiRequest {
    model: String,
    max_tokens: u32,
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct ApiResponse {
    content: Vec<ContentBlock>,
    stop_reason: Option<String>,
}

pub async fn ask_claude_api(messages: Vec<Message>, model: &str) -> Result<String, String> {
    let api_key = env::var("ANTHROPIC_API_KEY")
        .map_err(|_| "ANTHROPIC_API_KEY not set in .env".to_string())?;

    let client = reqwest::Client::new();

    let request_body = ApiRequest {
        model: model.to_string(),
        max_tokens: 1024,
        messages,
    };

    let response = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("API error {}: {}", status, body));
    }

    // reqwest's own json() reports every failure as "error decoding response body",
    // hiding whether the read or the parse failed, so split the two steps.
    let body = response
        .text()
        .await
        .map_err(|e| format!("could not read response body: {e:?}"))?;
    extract_text(&body)
}

// Replies can contain non-text blocks, which have no `text` field and made the
// old parser fail, so only blocks of type "text" are read.
fn extract_text(body: &str) -> Result<String, String> {
    let parsed: ApiResponse =
        serde_json::from_str(body).map_err(|e| format!("could not parse response: {e}"))?;

    let text = parsed
        .content
        .iter()
        .filter(|block| block.kind == "text")
        .filter_map(|block| block.text.as_deref())
        .collect::<Vec<_>>()
        .join("\n");

    if text.trim().is_empty() {
        let kinds: Vec<&str> = parsed.content.iter().map(|b| b.kind.as_str()).collect();
        return Err(format!(
            "no text in response (blocks: {kinds:?}, stop_reason: {:?})",
            parsed.stop_reason
        ));
    }

    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::extract_text;

    #[test]
    fn skips_non_text_blocks_and_joins_text_blocks() {
        let body = r#"{"content":[
            {"type":"thinking","thinking":"hmm"},
            {"type":"text","text":"first"},
            {"type":"text","text":"second"}
        ],"stop_reason":"end_turn"}"#;
        assert_eq!(extract_text(body).unwrap(), "first\nsecond");
    }

    #[test]
    fn reports_block_kinds_when_there_is_no_text() {
        let body = r#"{"content":[{"type":"thinking","thinking":"hmm"}],"stop_reason":"max_tokens"}"#;
        let err = extract_text(body).unwrap_err();
        assert!(err.contains("thinking") && err.contains("max_tokens"), "{err}");
    }

    #[test]
    fn malformed_json_is_a_parse_error() {
        assert!(extract_text("not json").unwrap_err().starts_with("could not parse response"));
    }
}