use serde::Deserialize;
use tauri::{AppHandle, LogicalSize, Manager};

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
