pub mod claude_api;
pub mod claude_code_search;
pub mod conversation;
pub mod error_log;
pub mod router;

use claude_api::{ask_claude_api, Message};
use conversation::ConversationState;
use error_log::ErrorLog;
use router::{classify, Route};
use tauri::{AppHandle, Emitter, State};

const SONNET: &str = "claude-sonnet-5";

const RETRY_PROMPT: &str = "Sorry, I couldn't get an answer just now. Want me to try again?";
const AGENTIC_NOT_READY: &str =
    "That sounds like a task that needs tools, which I can't run yet. I can talk it through with you instead if you like.";

// Never returns Err: failures become an assistant reply and an error-log entry,
// so the chat keeps going. Tauri still requires a Result for async commands
// that borrow state.
#[tauri::command]
pub async fn ask_brain(
    text: String,
    app: AppHandle,
    conversation: State<'_, ConversationState>,
    error_log: State<'_, ErrorLog>,
) -> Result<String, String> {
    conversation.push(Message::user(text.clone()));
    let history = conversation.snapshot();

    // Chat is the safe fallback: it can't run tools, so a failed classifier
    // costs a worse answer at most.
    let route = match classify(&text).await {
        Ok(route) => route,
        Err(e) => {
            record_error(&app, &error_log, "router", &e);
            Route::Chat
        }
    };
    println!("route: {:?}", route);

    let reply = match route {
        Route::Agentic => AGENTIC_NOT_READY.to_string(),
        // NeedsVault takes the plain chat path until RAG supplies vault context.
        Route::Chat | Route::NeedsVault => match ask_claude_api(history, SONNET).await {
            Ok(reply) => reply,
            Err(e) => {
                record_error(&app, &error_log, "chat", &e);
                RETRY_PROMPT.to_string()
            }
        },
    };

    conversation.push(Message::assistant(reply.clone()));
    Ok(reply)
}

fn record_error(app: &AppHandle, error_log: &ErrorLog, source: &str, message: &str) {
    let entry = error_log.push(source, message);
    let _ = app.emit("brain-error", entry);
}
