use std::fs;
use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::chat_client::IdentitySeed;

const IDENTITY_FILE_NAME: &str = "chat-identities.json";

#[derive(Debug, Clone)]
pub struct LocalIdentity {
    pub server_addr: String,
    pub server_public_key: String,
    pub account_id: String,
    pub display_name: String,
    pub identity_seed: IdentitySeed,
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct IdentityStore {
    last_connection: Option<StoredConnection>,
    identities: Vec<StoredIdentity>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct StoredConnection {
    server_addr: String,
    account_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct StoredIdentity {
    server_addr: String,
    #[serde(default)]
    server_public_key: String,
    account_id: String,
    #[serde(default)]
    display_name: String,
    identity_seed: String,
}

pub fn load_identity(
    app: &AppHandle,
    server_addr: &str,
    account_id: &str,
) -> Result<Option<LocalIdentity>, String> {
    let store = read_store(app)?;

    store
        .identities
        .iter()
        .find(|identity| identity.server_addr == server_addr && identity.account_id == account_id)
        .map(decode_identity)
        .transpose()
}

pub fn load_last_identity(app: &AppHandle) -> Result<Option<LocalIdentity>, String> {
    let store = read_store(app)?;
    let Some(last_connection) = &store.last_connection else {
        return Ok(None);
    };

    store
        .identities
        .iter()
        .find(|identity| {
            identity.server_addr == last_connection.server_addr
                && identity.account_id == last_connection.account_id
        })
        .map(decode_identity)
        .transpose()
}

pub fn save_identity(app: &AppHandle, identity: LocalIdentity) -> Result<(), String> {
    let mut store = read_store(app)?;

    store.identities.retain(|stored| {
        stored.server_addr != identity.server_addr || stored.account_id != identity.account_id
    });
    store.identities.push(StoredIdentity {
        server_addr: identity.server_addr.clone(),
        server_public_key: identity.server_public_key,
        account_id: identity.account_id.clone(),
        display_name: identity.display_name,
        identity_seed: STANDARD.encode(identity.identity_seed),
    });
    store.last_connection = Some(StoredConnection {
        server_addr: identity.server_addr,
        account_id: identity.account_id,
    });

    write_store(app, &store)
}

fn decode_identity(identity: &StoredIdentity) -> Result<LocalIdentity, String> {
    if identity.server_public_key.trim().is_empty() {
        return Err(
            "saved identity is missing the server public key; connect manually once".to_string(),
        );
    }

    let identity_seed = STANDARD
        .decode(&identity.identity_seed)
        .map_err(|_| "stored private key is not valid base64".to_string())?
        .try_into()
        .map_err(|_| "stored private key has an invalid length".to_string())?;

    Ok(LocalIdentity {
        server_addr: identity.server_addr.clone(),
        server_public_key: identity.server_public_key.clone(),
        account_id: identity.account_id.clone(),
        display_name: identity.display_name.clone(),
        identity_seed,
    })
}

fn read_store(app: &AppHandle) -> Result<IdentityStore, String> {
    let path = identity_store_path(app)?;

    if !path.exists() {
        return Ok(IdentityStore::default());
    }

    let contents = fs::read_to_string(&path)
        .map_err(|error| format!("failed to read local identity store: {error}"))?;

    serde_json::from_str(&contents)
        .map_err(|error| format!("failed to parse local identity store: {error}"))
}

fn write_store(app: &AppHandle, store: &IdentityStore) -> Result<(), String> {
    let path = identity_store_path(app)?;
    let parent = path
        .parent()
        .ok_or_else(|| "local identity store path has no parent directory".to_string())?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("failed to create local identity directory: {error}"))?;

    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;

        let contents = serde_json::to_vec_pretty(store)
            .map_err(|error| format!("failed to encode local identity store: {error}"))?;
        let mut options = fs::OpenOptions::new();

        options.create(true).truncate(true).write(true).mode(0o600);

        let mut file = options
            .open(&path)
            .map_err(|error| format!("failed to open local identity store: {error}"))?;

        file.write_all(&contents)
            .map_err(|error| format!("failed to write local identity store: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("failed to sync local identity store: {error}"))?;
    }

    #[cfg(not(unix))]
    {
        let contents = serde_json::to_string_pretty(store)
            .map_err(|error| format!("failed to encode local identity store: {error}"))?;

        fs::write(&path, contents)
            .map_err(|error| format!("failed to write local identity store: {error}"))?;
    }

    Ok(())
}

fn identity_store_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|path| path.join(IDENTITY_FILE_NAME))
        .map_err(|error| format!("failed to resolve app data directory: {error}"))
}
