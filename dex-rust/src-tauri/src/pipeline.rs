use crate::audio_modules::speaker::speak;
use crate::brain::{conversation::ConversationState, error_log::ErrorLog, record_error, think};
use crate::events::{emit_reply, emit_state, emit_transcript, PipelineState, TranscriptSource};
use tauri::{AppHandle, State};

// Joins the pipeline at the brain stage. The UI learns the outcome from events,
// never from this return value. Tauri requires a Result for async commands that
// borrow state.
#[tauri::command]
pub async fn process_text(
    text: String,
    app: AppHandle,
    conversation: State<'_, ConversationState>,
    error_log: State<'_, ErrorLog>,
) -> Result<(), String> {
    emit_transcript(&app, &text, TranscriptSource::Typed);
    emit_state(&app, PipelineState::Thinking);

    let reply = think(&text, &app, &conversation, &error_log).await;
    emit_reply(&app, &reply.text, reply.model, reply.latency_ms);

    // The apology is spoken too, so the user hears that something went wrong.
    let mut final_state = PipelineState::Idle;
    if reply.failed_stage.is_some() {
        final_state = PipelineState::Error;
        emit_state(&app, PipelineState::Error);
    } else {
        emit_state(&app, PipelineState::Speaking);
    }

    // `say` blocks until it finishes speaking; run it off the async runtime's threads.
    let spoken = reply.text;
    let spoke = tauri::async_runtime::spawn_blocking(move || speak(spoken, None))
        .await
        .map_err(|e| e.to_string())
        .and_then(|result| result);

    if let Err(e) = spoke {
        record_error(&app, &error_log, "speak", &e);
        final_state = PipelineState::Error;
    }

    emit_state(&app, final_state);
    Ok(())
}
