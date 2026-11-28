pub mod claude_api;
pub mod claude_code_search;
pub mod conversation;
pub mod error_log;
pub mod router;

use crate::events::emit_error;
use claude_api::{ask_claude_api, Message};
use conversation::ConversationState;
use error_log::ErrorLog;
use router::{classify, Route};
use std::time::Instant;
use tauri::{AppHandle, State};

const SONNET: &str = "claude-sonnet-5";
const NO_MODEL: &str = "none";

const RETRY_PROMPT: &str = "Sorry, I couldn't get an answer just now. Want me to try again?";
const AGENTIC_NOT_READY: &str =
    "That sounds like a task that needs tools, which I can't run yet. I can talk it through with you instead if you like.";

pub struct BrainReply {
    pub text: String,
    // The model that wrote `text`; NO_MODEL for canned replies.
    pub model: &'static str,
    pub latency_ms: u64,
    // Set only when the main answer failed and `text` is the apology.
    pub failed_stage: Option<&'static str>,
}

// Never fails: errors become an assistant reply plus an error-log entry,
// so the chat keeps going.
pub async fn think(
    text: &str,
    app: &AppHandle,
    conversation: &ConversationState,
    error_log: &ErrorLog,
) -> BrainReply {
    // The timer covers classification and the model call, which is the wait the
    // user feels. Speaking is not part of it.
    let started = Instant::now();

    conversation.push(Message::user(text));
    let history = conversation.snapshot();

    // Chat is the safe fallback: it can't run tools, so a failed classifier
    // costs a worse answer at most.
    let route = match classify(text).await {
        Ok(route) => route,
        Err(e) => {
            record_error(app, error_log, "router", &e);
            Route::Chat
        }
    };
    println!("route: {:?}", route);

    let (reply, model, failed_stage) = match route {
        Route::Agentic => (AGENTIC_NOT_READY.to_string(), NO_MODEL, None),
        // NeedsVault takes the plain chat path until RAG supplies vault context.
        Route::Chat | Route::NeedsVault => match ask_claude_api(history, SONNET).await {
            Ok(reply) => (reply, SONNET, None),
            Err(e) => {
                record_error(app, error_log, "chat", &e);
                (RETRY_PROMPT.to_string(), NO_MODEL, Some("chat"))
            }
        },
    };

    conversation.push(Message::assistant(reply.clone()));

    BrainReply {
        text: reply,
        model,
        latency_ms: started.elapsed().as_millis() as u64,
        failed_stage,
    }
}

// Temporary: replaced by `process_text` once the event pipeline is wired.
// Tauri requires a Result for async commands that borrow state.
#[tauri::command]
pub async fn ask_brain(
    text: String,
    app: AppHandle,
    conversation: State<'_, ConversationState>,
    error_log: State<'_, ErrorLog>,
) -> Result<String, String> {
    Ok(think(&text, &app, &conversation, &error_log).await.text)
}

pub fn record_error(app: &AppHandle, error_log: &ErrorLog, source: &str, message: &str) {
    error_log.push(source, message);
    emit_error(app, source, message);
}
