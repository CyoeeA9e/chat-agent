use tauri::State;

use super::BackendState;
use super::models::UiAck;

#[tauri::command]
pub fn toggle_notifications(state: State<'_, BackendState>) -> Result<UiAck, String> {
    let muted = state.with_ui(|ui| {
        ui.notifications_muted = !ui.notifications_muted;
        ui.last_action = Some("header.toggle_notifications".to_string());
        ui.notifications_muted
    })?;

    Ok(UiAck::ok(
        "header",
        "toggle_notifications",
        format!("notifications muted: {muted}"),
    ))
}

#[tauri::command]
pub fn open_pinned_messages(state: State<'_, BackendState>) -> Result<UiAck, String> {
    state.with_ui(|ui| {
        ui.last_action = Some("header.open_pinned_messages".to_string());
    })?;

    Ok(UiAck::ok(
        "header",
        "open_pinned_messages",
        "pinned messages panel requested",
    ))
}

#[tauri::command]
pub fn open_inbox(state: State<'_, BackendState>) -> Result<UiAck, String> {
    state.with_ui(|ui| {
        ui.last_action = Some("header.open_inbox".to_string());
    })?;

    Ok(UiAck::ok("header", "open_inbox", "inbox requested"))
}

#[tauri::command]
pub fn search_messages(query: String, state: State<'_, BackendState>) -> Result<UiAck, String> {
    let normalized = query.trim().to_string();

    state.with_ui(|ui| {
        ui.search_query = normalized.clone();
        ui.last_action = Some("header.search_messages".to_string());
    })?;

    Ok(UiAck::ok(
        "header",
        "search_messages",
        format!("search query set to {normalized:?}"),
    ))
}

#[tauri::command]
pub fn mark_topic_read(topic_id: String, state: State<'_, BackendState>) -> Result<UiAck, String> {
    if topic_id.trim().is_empty() {
        return Err("topic_id cannot be empty".to_string());
    }

    let selected = topic_id.clone();

    state.with_ui(|ui| {
        ui.last_action = Some("header.mark_topic_read".to_string());
    })?;

    Ok(UiAck::ok(
        "header",
        "mark_topic_read",
        format!("marked topic {selected} as read"),
    ))
}
