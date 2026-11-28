use crate::brain::error_log::now_secs;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum PipelineState {
    Idle,
    Listening,
    Transcribing,
    Thinking,
    Speaking,
    Error,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum TranscriptSource {
    Voice,
    Typed,
}

#[derive(Serialize, Clone)]
pub struct TranscriptPayload {
    pub text: String,
    pub source: TranscriptSource,
    pub at: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReplyPayload {
    pub text: String,
    pub at: String,
    pub model: String,
    pub latency_ms: u64,
}

#[derive(Serialize, Clone)]
pub struct ErrorPayload {
    pub stage: String,
    pub message: String,
}

pub fn emit_state(app: &AppHandle, state: PipelineState) {
    emit(app, "dex://state", state);
}

pub fn emit_transcript(app: &AppHandle, text: &str, source: TranscriptSource) {
    let payload = TranscriptPayload {
        text: text.to_string(),
        source,
        at: now_iso(),
    };
    emit(app, "dex://transcript", payload);
}

pub fn emit_reply(app: &AppHandle, text: &str, model: &str, latency_ms: u64) {
    let payload = ReplyPayload {
        text: text.to_string(),
        at: now_iso(),
        model: model.to_string(),
        latency_ms,
    };
    emit(app, "dex://reply", payload);
}

pub fn emit_error(app: &AppHandle, stage: &str, message: &str) {
    let payload = ErrorPayload {
        stage: stage.to_string(),
        message: message.to_string(),
    };
    emit(app, "dex://error", payload);
}

// A failed emit can't fail the pipeline, but it must not be silent either:
// Tauri rejects invalid event names, and ignoring that would look like "no listener".
fn emit<S: Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
    if let Err(e) = app.emit(event, payload) {
        eprintln!("emit {event} failed: {e}");
    }
}

pub fn now_iso() -> String {
    iso_utc(now_secs())
}

// Hand-rolled to avoid a date crate for one format (civil-from-days, Howard Hinnant).
fn iso_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::{iso_utc, PipelineState, ReplyPayload, TranscriptPayload, TranscriptSource};

    #[test]
    fn iso_utc_matches_known_timestamps() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_utc(1_000_000_000), "2001-09-09T01:46:40Z");
        assert_eq!(iso_utc(1_795_881_240), "2026-11-28T15:54:00Z");
    }

    #[test]
    fn state_serializes_as_lowercase_string() {
        assert_eq!(serde_json::to_string(&PipelineState::Thinking).unwrap(), "\"thinking\"");
    }

    #[test]
    fn payloads_use_the_contract_field_names() {
        let reply = ReplyPayload {
            text: "hi".into(),
            at: "t".into(),
            model: "m".into(),
            latency_ms: 5,
        };
        assert!(serde_json::to_string(&reply).unwrap().contains("\"latencyMs\":5"));

        let transcript = TranscriptPayload {
            text: "hi".into(),
            source: TranscriptSource::Typed,
            at: "t".into(),
        };
        assert!(serde_json::to_string(&transcript).unwrap().contains("\"source\":\"typed\""));
    }
}
