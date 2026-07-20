use tauri::State;

use super::BackendState;
use super::models::{CreatedTopicStub, TopicDto, TopicToggleStub, UiAck};

#[tauri::command]
pub async fn list_topics(
    bot_account_id: String,
    state: State<'_, BackendState>,
) -> Result<Vec<TopicDto>, String> {
    let bot_account_id = bot_account_id.trim();

    if bot_account_id.is_empty() {
        return Err("bot_account_id cannot be empty".to_string());
    }

    state.list_chat_topics(bot_account_id.to_string()).await
}

#[tauri::command]
pub fn select_topic(topic_id: String, state: State<'_, BackendState>) -> Result<UiAck, String> {
    if topic_id.trim().is_empty() {
        return Err("topic_id cannot be empty".to_string());
    }

    let selected = topic_id.clone();

    state.with_ui(|ui| {
        ui.selected_topic_id = Some(topic_id);
        ui.last_action = Some("topic.select_topic".to_string());
    })?;

    Ok(UiAck::ok(
        "topic",
        "select_topic",
        format!("selected topic {selected}"),
    ))
}

#[tauri::command]
pub fn toggle_topic_collapsed(
    topic_id: String,
    collapsed: bool,
    state: State<'_, BackendState>,
) -> Result<TopicToggleStub, String> {
    if topic_id.trim().is_empty() {
        return Err("topic_id cannot be empty".to_string());
    }

    let id = topic_id.clone();

    state.with_ui(|ui| {
        if collapsed {
            ui.collapsed_topics.insert(topic_id);
        } else {
            ui.collapsed_topics.remove(&topic_id);
        }

        ui.last_action = Some("topic.toggle_topic_collapsed".to_string());
    })?;

    Ok(TopicToggleStub { id, collapsed })
}

#[tauri::command]
pub fn create_topic(
    parent_topic_id: Option<String>,
    state: State<'_, BackendState>,
) -> Result<CreatedTopicStub, String> {
    if matches!(parent_topic_id.as_deref(), Some("")) {
        return Err("parent_topic_id cannot be empty when provided".to_string());
    }

    state.with_ui(|ui| {
        ui.created_topic_count += 1;
        ui.last_action = Some("topic.create_topic".to_string());
        let id = format!("local-topic-{}", ui.created_topic_count);
        let name = format!("new-topic-{}", ui.created_topic_count);

        ui.messages_by_topic.entry(id.clone()).or_default();

        CreatedTopicStub {
            id,
            parent_topic_id,
            name,
            kind: "text",
        }
    })
}
