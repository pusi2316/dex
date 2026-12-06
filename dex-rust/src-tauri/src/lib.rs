mod audio_modules;
mod brain;
mod events;
mod pipeline;
mod transcription;
mod window;

use audio_modules::recorder::{toggle_recording, toggle_recording_internal, RecordingState};
use audio_modules::speaker::speak;
use audio_modules::tts::TtsState;
use audio_modules::whisper_state::WhisperState;
use brain::{
    conversation::{reset_conversation, ConversationState},
    error_log::{get_error_log, ErrorLog},
};
use pipeline::process_text;
use tauri::Manager;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use transcription::transcriber::transcribe;
use window::{build_tray, hide_panel, on_window_event, quit_app, set_panel_mode, PanelState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    dotenvy::dotenv().ok();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_positioner::init())
        .manage(RecordingState::new())
        .manage(WhisperState::new())
        .manage(ConversationState::new())
        .manage(PanelState::default())
        .on_window_event(on_window_event)
        .setup(|app| {
            // Menu bar app: no dock icon and no app menu.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let _handle = app.handle().clone();
            // app_data_dir needs the app handle, so these can't go through Builder::manage.
            let data_dir = app.path().app_data_dir()?;
            app.manage(ErrorLog::load(data_dir.join("error_log.jsonl")));
            app.manage(TtsState::load(std::env::var("TTS_MODEL_DIR").ok(), &data_dir));
            build_tray(app)?;
            app.global_shortcut().on_shortcut(
                "CommandOrControl+Shift+Space",
                move |app_handle, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        let state = app_handle.state::<RecordingState>();
                        match toggle_recording_internal(&state) {
                            Ok(status) => println!("Recording: {}", status),
                            Err(e) => eprintln!("Recording error: {}", e),
                        }
                    }
                },
            )?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            speak,
            toggle_recording,
            transcribe,
            process_text,
            reset_conversation,
            set_panel_mode,
            hide_panel,
            quit_app,
            get_error_log,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
