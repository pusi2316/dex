use serde::Deserialize;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, LogicalSize, Manager};
use tauri_plugin_positioner::{Position, WindowExt};

// Step 5 looks the tray up by this id to swap the icon while listening.
pub const TRAY_ID: &str = "dex";

const PANEL_WIDTH: f64 = 360.0;
const COMPACT_HEIGHT: f64 = 250.0;
const EXPANDED_HEIGHT: f64 = 620.0;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelMode {
    Compact,
    Expanded,
}

impl PanelMode {
    fn height(&self) -> f64 {
        match self {
            PanelMode::Compact => COMPACT_HEIGHT,
            PanelMode::Expanded => EXPANDED_HEIGHT,
        }
    }
}

#[tauri::command]
pub fn set_panel_mode(app: AppHandle, mode: PanelMode) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;

    window
        .set_size(LogicalSize::new(PANEL_WIDTH, mode.height()))
        .map_err(|e| e.to_string())
}

// With no title bar, these two replace the window's own minimize and close buttons.
#[tauri::command]
pub fn minimize_panel(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;

    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

pub fn build_tray(app: &App) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(tauri::include_image!("icons/tray-idle.png"))
        .icon_as_template(true)
        .tooltip("Dex")
        .on_tray_icon_event(|tray, event| {
            // The positioner learns where the icon is from these events.
            tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);

            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_panel(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

pub fn toggle_panel(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        eprintln!("toggle_panel: main window not found");
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return;
    }

    // Positioning needs the tray rect from an earlier tray event; if it fails the
    // panel should still open, just not under the icon.
    if let Err(e) = window.move_window(Position::TrayCenter) {
        eprintln!("toggle_panel: could not position under the tray icon: {e}");
    }
    let _ = window.show();
    let _ = window.set_focus();
}

#[cfg(test)]
mod tests {
    use super::PanelMode;

    #[test]
    fn mode_deserializes_from_lowercase_and_maps_to_the_spec_heights() {
        let compact: PanelMode = serde_json::from_str("\"compact\"").unwrap();
        let expanded: PanelMode = serde_json::from_str("\"expanded\"").unwrap();
        assert_eq!(compact.height(), 250.0);
        assert_eq!(expanded.height(), 620.0);
    }
}
