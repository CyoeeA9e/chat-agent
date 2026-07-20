use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const BOT_FILE_NAME: &str = "chat-bots.json";

#[derive(Debug, Clone)]
pub struct LocalBot {
    pub id: String,
    pub account_id: Option<String>,
    pub name: String,
    pub initials: String,
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct BotStore {
    bots: Vec<StoredBot>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct StoredBot {
    id: String,
    account_id: Option<String>,
    name: String,
    initials: String,
}

pub fn save_bot(app: &AppHandle, bot: LocalBot) -> Result<(), String> {
    let mut store = read_store(app)?;

    store
        .bots
        .retain(|stored| stored.id != bot.id && stored.account_id != bot.account_id);
    store.bots.push(StoredBot {
        id: bot.id,
        account_id: bot.account_id,
        name: bot.name,
        initials: bot.initials,
    });

    write_store(app, &store)
}

fn read_store(app: &AppHandle) -> Result<BotStore, String> {
    let path = bot_store_path(app)?;

    if !path.exists() {
        return Ok(BotStore::default());
    }

    let contents =
        fs::read_to_string(&path).map_err(|error| format!("failed to read bot store: {error}"))?;

    serde_json::from_str(&contents).map_err(|error| format!("failed to parse bot store: {error}"))
}

fn write_store(app: &AppHandle, store: &BotStore) -> Result<(), String> {
    let path = bot_store_path(app)?;
    let parent = path
        .parent()
        .ok_or_else(|| "bot store path has no parent directory".to_string())?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("failed to create bot store directory: {error}"))?;

    let contents = serde_json::to_vec_pretty(store)
        .map_err(|error| format!("failed to encode bot store: {error}"))?;

    fs::write(&path, contents).map_err(|error| format!("failed to write bot store: {error}"))
}

fn bot_store_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|path| path.join(BOT_FILE_NAME))
        .map_err(|error| format!("failed to resolve app data directory: {error}"))
}
