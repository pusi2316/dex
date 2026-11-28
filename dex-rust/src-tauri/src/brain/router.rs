use crate::brain::claude_api::{ask_claude_api, Message};

#[derive(Debug, PartialEq)]
pub enum Route {
    Chat,
    NeedsVault,
    Agentic,
}

impl Route {
    // Only the first word is read so a chatty reply ("agentic, because...")
    // still routes. Anything unrecognised becomes Chat: a wrong Agentic can
    // run tools from a voice command, a wrong Chat is just a worse answer.
    pub fn from_label(reply: &str) -> Route {
        let first_word = reply
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .find(|word| !word.is_empty())
            .unwrap_or("")
            .to_lowercase();

        match first_word.as_str() {
            "agentic" => Route::Agentic,
            "needs_vault" => Route::NeedsVault,
            _ => Route::Chat,
        }
    }
}

const HAIKU: &str = "claude-haiku-4-5-20251001";

pub async fn classify(transcript: &str) -> Result<Route, String> {
    let prompt = format!(
        "Classify the user's message with exactly one label.\n\n\
         chat: conversation, questions, advice or planning that needs no tools and no personal notes.\n\
         needs_vault: needs searching the user's personal notes.\n\
         agentic: asks for an action that needs tools, such as reading, creating or changing files, or running commands.\n\n\
         Reply with the label first and nothing else.\n\nMessage: {}",
        transcript
    );

    let reply = ask_claude_api(vec![Message::user(prompt)], HAIKU).await?;
    Ok(Route::from_label(&reply))
}

#[cfg(test)]
mod tests {
    use super::Route;

    #[test]
    fn exact_labels() {
        assert_eq!(Route::from_label("chat"), Route::Chat);
        assert_eq!(Route::from_label("needs_vault"), Route::NeedsVault);
        assert_eq!(Route::from_label("agentic"), Route::Agentic);
    }

    #[test]
    fn tolerates_case_whitespace_and_quoting() {
        assert_eq!(Route::from_label("  Agentic\n"), Route::Agentic);
        assert_eq!(Route::from_label("`needs_vault`"), Route::NeedsVault);
        assert_eq!(Route::from_label("\"AGENTIC\"."), Route::Agentic);
    }

    #[test]
    fn chatty_reply_still_routes_on_first_word() {
        assert_eq!(
            Route::from_label("agentic, because the user wants to open a file"),
            Route::Agentic
        );
    }

    #[test]
    fn unrecognised_or_empty_falls_back_to_chat() {
        assert_eq!(Route::from_label(""), Route::Chat);
        assert_eq!(Route::from_label("   "), Route::Chat);
        assert_eq!(Route::from_label("I think this needs tools"), Route::Chat);
        assert_eq!(Route::from_label("not_agentic"), Route::Chat);
    }
}
