use tauri::{AppHandle, State};

use super::BackendState;
use super::bot_store::{self, LocalBot};
use super::models::{BotCandidateDto, CreatedBotStub, UiAck};

#[tauri::command]
pub fn select_bot(bot_id: String, state: State<'_, BackendState>) -> Result<UiAck, String> {
    if bot_id.trim().is_empty() {
        return Err("bot_id cannot be empty".to_string());
    }

    let selected = bot_id.clone();

    state.with_ui(|ui| {
        ui.selected_bot_id = Some(bot_id);
        ui.last_action = Some("bot.select_bot".to_string());
    })?;

    Ok(UiAck::ok(
        "bot",
        "select_bot",
        format!("selected bot {selected}"),
    ))
}

#[tauri::command]
pub async fn list_bot_candidates(
    state: State<'_, BackendState>,
) -> Result<Vec<BotCandidateDto>, String> {
    state.list_bot_candidates().await
}

#[tauri::command]
pub async fn list_saved_bots(
    state: State<'_, BackendState>,
) -> Result<Vec<CreatedBotStub>, String> {
    let status = state.chat_status().await;
    if !status.authenticated {
        return Ok(Vec::new());
    }

    let candidates = state.list_bot_candidates().await?;

    Ok(candidates
        .into_iter()
        .map(|candidate| CreatedBotStub {
            id: candidate.account_id.clone(),
            account_id: Some(candidate.account_id),
            name: candidate.display_name,
            initials: candidate.initials,
            online: candidate.online,
        })
        .collect())
}

#[tauri::command]
pub async fn add_bot(
    bot_account_id: Option<String>,
    bot_name: Option<String>,
    app: AppHandle,
    state: State<'_, BackendState>,
) -> Result<CreatedBotStub, String> {
    let candidates = state.list_bot_candidates().await.unwrap_or_default();
    let created = state.with_ui(|ui| {
        ui.created_bot_count += 1;

        let name = bot_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("New Bot {}", ui.created_bot_count));
        let initials = bot_initials(&name);
        let account_id = bot_account_id
            .as_deref()
            .map(str::trim)
            .filter(|account_id| !account_id.is_empty())
            .map(str::to_string);
        let id = account_id
            .as_ref()
            .cloned()
            .unwrap_or_else(|| format!("local-bot-{}", ui.created_bot_count));
        let online = account_id
            .as_deref()
            .and_then(|account_id| {
                candidates
                    .iter()
                    .find(|candidate| candidate.account_id == account_id)
            })
            .map(|candidate| candidate.online)
            .unwrap_or(false);

        ui.selected_bot_id = Some(id.clone());
        ui.last_action = Some("bot.add_bot".to_string());

        CreatedBotStub {
            id,
            account_id,
            name,
            initials,
            online,
        }
    })?;

    bot_store::save_bot(
        &app,
        LocalBot {
            id: created.id.clone(),
            account_id: created.account_id.clone(),
            name: created.name.clone(),
            initials: created.initials.clone(),
        },
    )?;

    Ok(created)
}

#[tauri::command]
pub fn open_bot_settings(bot_id: String, state: State<'_, BackendState>) -> Result<UiAck, String> {
    if bot_id.trim().is_empty() {
        return Err("bot_id cannot be empty".to_string());
    }

    let selected = bot_id.clone();

    state.with_ui(|ui| {
        ui.selected_bot_id = Some(bot_id);
        ui.last_action = Some("bot.open_bot_settings".to_string());
    })?;

    Ok(UiAck::ok(
        "bot",
        "open_bot_settings",
        format!("bot settings requested for {selected}"),
    ))
}

fn bot_initials(name: &str) -> String {
    let initials = name
        .split(|ch: char| ch.is_whitespace() || matches!(ch, '-' | '_' | '.'))
        .filter(|part| !part.is_empty())
        .take(2)
        .filter_map(|part| part.chars().next())
        .flat_map(char::to_uppercase)
        .collect::<String>();

    if initials.is_empty() {
        "BT".to_string()
    } else {
        initials
    }
}
