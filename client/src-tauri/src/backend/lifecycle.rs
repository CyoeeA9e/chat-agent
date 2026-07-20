use tauri::{AppHandle, Manager, State};

use super::BackendState;
use super::models::UiAck;

#[tauri::command]
pub fn frontend_ready(
    app_handle: AppHandle,
    state: State<'_, BackendState>,
) -> Result<UiAck, String> {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.show();
    }

    state.with_ui(|ui| {
        ui.last_action = Some("lifecycle.frontend_ready".to_string());
    })?;

    Ok(UiAck::ok(
        "lifecycle",
        "frontend_ready",
        "frontend reported ready; main window show requested",
    ))
}
