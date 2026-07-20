use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, State};
use tokio::time::sleep;
use uuid::Uuid;

use super::BackendState;
use super::chat_client::ChatSession;
use super::key_store;
use super::models::{MessageDto, MessagePageDto, PickerStub, UiAck};

const DEFAULT_MESSAGE_LIMIT: usize = 50;
const MAX_MESSAGE_LIMIT: usize = 100;
const CHAT_MESSAGE_CREATED_EVENT: &str = "chat-message-created";
const SUBSCRIPTION_RECONNECT_DELAY: Duration = Duration::from_secs(2);

#[tauri::command]
pub async fn list_topic_messages(
    topic_id: String,
    target_bot_account_id: Option<String>,
    limit: Option<usize>,
    before_message_id: Option<String>,
    state: State<'_, BackendState>,
) -> Result<MessagePageDto, String> {
    let topic_id = validate_id("topic_id", topic_id)?;
    let target_bot_account_id =
        normalize_optional_id("target_bot_account_id", target_bot_account_id)?;
    let limit = limit
        .unwrap_or(DEFAULT_MESSAGE_LIMIT)
        .clamp(1, MAX_MESSAGE_LIMIT);

    if let Some(page) = state
        .list_chat_messages(
            topic_id.clone(),
            target_bot_account_id,
            limit,
            before_message_id.clone(),
        )
        .await?
    {
        state.with_ui(|ui| {
            ui.last_action = Some("message.list_topic_messages.remote".to_string());
        })?;

        return Ok(page);
    }

    state.with_ui(|ui| {
        ui.last_action = Some("message.list_topic_messages".to_string());

        let all_messages = ui.messages_by_topic.entry(topic_id.clone()).or_default();
        let end_index = before_message_id
            .as_ref()
            .and_then(|id| all_messages.iter().position(|message| message.id == *id))
            .unwrap_or(all_messages.len());
        let start_index = end_index.saturating_sub(limit);
        let messages = all_messages[start_index..end_index].to_vec();

        MessagePageDto {
            topic_id: topic_id,
            messages,
            has_more: start_index > 0,
        }
    })
}

#[tauri::command]
pub fn update_message_draft(
    draft: String,
    state: State<'_, BackendState>,
) -> Result<UiAck, String> {
    state.with_ui(|ui| {
        ui.message_draft = draft;
        ui.last_action = Some("message.update_message_draft".to_string());
    })?;

    Ok(UiAck::ok(
        "message",
        "update_message_draft",
        "message draft updated",
    ))
}

#[tauri::command]
pub async fn send_message(
    topic_id: String,
    target_bot_account_id: Option<String>,
    content: String,
    state: State<'_, BackendState>,
) -> Result<MessageDto, String> {
    let topic_id = validate_id("topic_id", topic_id)?;
    let target_bot_account_id =
        normalize_optional_id("target_bot_account_id", target_bot_account_id)?;

    let normalized = content.trim().to_string();

    if normalized.is_empty() {
        return Err("message content cannot be empty".to_string());
    }

    if let Some(message) = state
        .send_chat_message(topic_id.clone(), target_bot_account_id, normalized.clone())
        .await?
    {
        state.with_ui(|ui| {
            ui.message_draft.clear();
            ui.last_action = Some("message.send_message.remote".to_string());
        })?;

        return Ok(message);
    }

    state.with_ui(|ui| {
        let message = MessageDto {
            id: Uuid::new_v4().to_string(),
            topic_id: topic_id.clone(),
            sender_account_id: "local".to_string(),
            target_bot_account_id: None,
            author: "You".to_string(),
            role: Some("local".to_string()),
            time: "Just now".to_string(),
            content: normalized,
            reactions: Vec::new(),
            pending: false,
        };

        ui.message_draft.clear();
        ui.messages_by_topic
            .entry(topic_id)
            .or_default()
            .push(message.clone());
        ui.last_action = Some("message.send_message".to_string());

        message
    })
}

#[tauri::command]
pub fn subscribe_bot_messages(
    bot_account_id: String,
    app: AppHandle,
    state: State<'_, BackendState>,
) -> Result<UiAck, String> {
    let bot_account_id = validate_id("bot_account_id", bot_account_id)?;
    let Some(_) = key_store::load_last_identity(&app)? else {
        return Err("chat connection is not configured".to_string());
    };
    let Some(generation) = state.claim_bot_subscription(&bot_account_id)? else {
        return Ok(UiAck::ok(
            "message",
            "subscribe_bot_messages",
            format!("already subscribed to {bot_account_id}"),
        ));
    };
    let task_app = app.clone();
    let task_bot_account_id = bot_account_id.clone();

    tauri::async_runtime::spawn(async move {
        run_message_subscription(task_app, task_bot_account_id, generation).await;
    });

    Ok(UiAck::ok(
        "message",
        "subscribe_bot_messages",
        format!("subscribed to {bot_account_id}"),
    ))
}

#[tauri::command]
pub fn open_attachment_picker(state: State<'_, BackendState>) -> Result<PickerStub, String> {
    open_picker("attachment", state)
}

#[tauri::command]
pub fn open_gift_picker(state: State<'_, BackendState>) -> Result<PickerStub, String> {
    open_picker("gift", state)
}

#[tauri::command]
pub fn open_gif_picker(state: State<'_, BackendState>) -> Result<PickerStub, String> {
    open_picker("gif", state)
}

#[tauri::command]
pub fn open_emoji_picker(state: State<'_, BackendState>) -> Result<PickerStub, String> {
    open_picker("emoji", state)
}

fn open_picker(picker: &'static str, state: State<'_, BackendState>) -> Result<PickerStub, String> {
    state.with_ui(|ui| {
        ui.last_action = Some(format!("message.open_{picker}_picker"));
    })?;

    Ok(PickerStub {
        picker,
        opened: false,
    })
}

fn validate_id(name: &str, value: String) -> Result<String, String> {
    let trimmed = value.trim();

    if trimmed.is_empty() {
        return Err(format!("{name} cannot be empty"));
    }

    Ok(trimmed.to_string())
}

fn normalize_optional_id(name: &str, value: Option<String>) -> Result<Option<String>, String> {
    value.map(|value| validate_id(name, value)).transpose()
}

async fn run_message_subscription(app: AppHandle, bot_account_id: String, generation: u64) {
    loop {
        if !message_subscription_active(&app, generation, &bot_account_id) {
            return;
        }

        if let Err(error) = run_message_subscription_once(&app, &bot_account_id, generation).await {
            eprintln!("message subscription for bot {bot_account_id} failed: {error}");
            sleep(SUBSCRIPTION_RECONNECT_DELAY).await;
            continue;
        }

        return;
    }
}

async fn run_message_subscription_once(
    app: &AppHandle,
    bot_account_id: &str,
    generation: u64,
) -> Result<(), String> {
    let identity = key_store::load_last_identity(app)?
        .ok_or_else(|| "chat connection is not configured".to_string())?;
    let mut session = ChatSession::connect(
        identity.server_addr,
        identity.server_public_key,
        Some(identity.account_id),
        identity.display_name,
        identity.identity_seed,
    )
    .await?;

    session.subscribe_bot(bot_account_id.to_string()).await?;

    loop {
        if !message_subscription_active(app, generation, bot_account_id) {
            return Ok(());
        }

        let Some(message) = session.next_message().await? else {
            return Err("subscription stream closed".to_string());
        };

        let _ = app.emit(CHAT_MESSAGE_CREATED_EVENT, message);
    }
}

fn message_subscription_active(app: &AppHandle, generation: u64, bot_account_id: &str) -> bool {
    app.state::<BackendState>()
        .message_subscription_active(generation, bot_account_id)
        .unwrap_or(false)
}
