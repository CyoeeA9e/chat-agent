use tauri::{AppHandle, State};

use super::BackendState;
use super::chat_client::ChatSession;
use super::key_store::{self, LocalIdentity};
use super::models::ChatStatusDto;

#[tauri::command]
pub async fn chat_connect(
    server_addr: String,
    server_public_key: String,
    account_id: Option<String>,
    display_name: String,
    app: AppHandle,
    state: State<'_, BackendState>,
) -> Result<ChatStatusDto, String> {
    let server_addr = validate_non_empty("server address", server_addr)?;
    let server_public_key = ChatSession::normalize_server_public_key(server_public_key)?;
    let account_id = account_id
        .as_deref()
        .map(str::trim)
        .filter(|account_id| !account_id.is_empty())
        .map(str::to_string);
    let display_name = display_name.trim().to_string();
    let identity = match account_id.as_deref() {
        Some(account_id) => key_store::load_identity(&app, &server_addr, account_id)?,
        None => None,
    };
    let identity_seed = identity
        .as_ref()
        .map(|identity| identity.identity_seed)
        .unwrap_or_else(ChatSession::generate_identity_seed);
    let requested_account_id = account_id
        .or_else(|| {
            identity
                .as_ref()
                .map(|identity| identity.account_id.clone())
        })
        .or_else(|| Some(ChatSession::account_id_from_identity_seed(identity_seed)));
    let session = ChatSession::connect(
        server_addr.clone(),
        server_public_key.clone(),
        requested_account_id.clone(),
        display_name.clone(),
        identity_seed,
    )
    .await?;
    let status = state.replace_chat_session(session).await;
    let connected_account_id = status
        .account_id
        .clone()
        .or(requested_account_id)
        .ok_or_else(|| "chat-server did not return an account id".to_string())?;

    key_store::save_identity(
        &app,
        LocalIdentity {
            server_addr,
            server_public_key,
            account_id: connected_account_id,
            display_name,
            identity_seed,
        },
    )?;

    Ok(status)
}

#[tauri::command]
pub async fn chat_auto_connect(
    app: AppHandle,
    state: State<'_, BackendState>,
) -> Result<ChatStatusDto, String> {
    let Some(identity) = key_store::load_last_identity(&app)? else {
        return Ok(ChatStatusDto::disconnected("no saved connection"));
    };
    let session = ChatSession::connect(
        identity.server_addr,
        identity.server_public_key,
        Some(identity.account_id),
        identity.display_name,
        identity.identity_seed,
    )
    .await?;

    Ok(state.replace_chat_session(session).await)
}

#[tauri::command]
pub async fn chat_status(state: State<'_, BackendState>) -> Result<ChatStatusDto, String> {
    Ok(state.chat_status().await)
}

fn validate_non_empty(name: &str, value: String) -> Result<String, String> {
    let value = value.trim();

    if value.is_empty() {
        Err(format!("{name} cannot be empty"))
    } else {
        Ok(value.to_string())
    }
}
