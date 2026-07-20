use tauri::State;

use super::BackendState;
use super::models::{SettingBoolStub, UiAck};

#[tauri::command]
pub fn open_settings(state: State<'_, BackendState>) -> Result<UiAck, String> {
    state.with_ui(|ui| {
        ui.settings_open = true;
        ui.last_action = Some("settings.open_settings".to_string());
    })?;

    Ok(UiAck::ok("settings", "open_settings", "settings opened"))
}

#[tauri::command]
pub fn close_settings(state: State<'_, BackendState>) -> Result<UiAck, String> {
    state.with_ui(|ui| {
        ui.settings_open = false;
        ui.last_action = Some("settings.close_settings".to_string());
    })?;

    Ok(UiAck::ok("settings", "close_settings", "settings closed"))
}

#[tauri::command]
pub fn select_settings_section(
    section_id: String,
    state: State<'_, BackendState>,
) -> Result<UiAck, String> {
    if section_id.trim().is_empty() {
        return Err("section_id cannot be empty".to_string());
    }

    let selected = section_id.clone();

    state.with_ui(|ui| {
        ui.active_settings_section = section_id;
        ui.last_action = Some("settings.select_settings_section".to_string());
    })?;

    Ok(UiAck::ok(
        "settings",
        "select_settings_section",
        format!("selected settings section {selected}"),
    ))
}

#[tauri::command]
pub fn update_setting_bool(
    key: String,
    value: bool,
    state: State<'_, BackendState>,
) -> Result<SettingBoolStub, String> {
    match key.as_str() {
        "compactMessageLayout" => {
            state.with_ui(|ui| {
                ui.compact_message_layout = value;
                ui.last_action = Some("settings.update_setting_bool".to_string());
            })?;
        }
        "markdownPreview" => {
            state.with_ui(|ui| {
                ui.markdown_preview = value;
                ui.last_action = Some("settings.update_setting_bool".to_string());
            })?;
        }
        _ => return Err(format!("unknown boolean setting key: {key}")),
    }

    Ok(SettingBoolStub { key, value })
}
