use std::collections::HashMap;
use std::error::Error;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use botchat_sdk::client::IdentitySeed;
use botchat_sdk::protocol::dto::{AccountType, MessageDto};
use botchat_sdk::{ChatClient, ConnectConfig};
use tokio::time::sleep;

const COMPOSER_BIN: &str = "composer";

struct ComposerSession {
    stdin: std::process::ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
}

#[derive(Clone)]
struct BotConfig {
    server_addr: String,
    server_public_key: String,
    identity_seed: IdentitySeed,
    account_id: Option<String>,
    display_name: String,
    account_type: AccountType,
    topic_id: String,
    control_topic_id: String,
    reconnect_delay_secs: u64,
    log_path: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config = BotConfig::from_env()?;
    run_subscription_bot(config).await
}

async fn run_subscription_bot(config: BotConfig) -> Result<(), Box<dyn Error>> {
    log(&config, format!("composer-bot starting; server={}", config.server_addr));

    loop {
        if let Err(error) = run_session(&config).await {
            log(&config, format!("session error: {}; reconnecting in {}s", error, config.reconnect_delay_secs));
            sleep(Duration::from_secs(config.reconnect_delay_secs)).await;
        }
    }
}

async fn run_session(config: &BotConfig) -> Result<(), Box<dyn Error>> {
    async fn connect_client(config: &BotConfig, suffix: &str) -> Result<ChatClient, String> {
        ChatClient::connect(ConnectConfig {
            server_addr: config.server_addr.clone(),
            server_public_key: config.server_public_key.clone(),
            identity_seed: config.identity_seed,
            account_id: config.account_id.clone(),
            display_name: Some(format!("{}_{}", config.display_name, suffix)),
            account_type: config.account_type,
        }).await.map_err(|e| e.to_string())
    }

    let mut event_client = match connect_client(config, "evt").await {
        Ok(c) => c,
        Err(e) => { log(config, format!("connect evt failed: {e}")); return Err(e.into()); }
    };
    let mut send_client = match connect_client(config, "snd").await {
        Ok(c) => c,
        Err(e) => { log(config, format!("connect snd failed: {e}")); return Err(e.into()); }
    };
    let bot_id = event_client.account_id().to_string();
    log(config, format!("connected as {bot_id}"));

    let mut composer = match start_composer() {
        Ok(c) => c,
        Err(e) => { log(config, format!("composer start failed: {e}")); return Err(e.into()); }
    };
    log(config, "composer started".to_string());

    let mut sessions: HashMap<String, String> = HashMap::new();
    drain_initial_composer_events(&mut composer)?;

    while let Some(msg) = event_client.next_message().await? {
        println!("[{}] {}: {}", msg.id, msg.sender_account_id, msg.body);

        if msg.sender_account_id == bot_id { continue; }

        let is_command = msg.body.starts_with('!');
        let is_default_topic = msg.topic_id == "default";

        // Commands: always handle
        if let Some(cmd) = msg.body.strip_prefix('!') {
            let cmd_name = cmd.trim_start().split_whitespace().next().unwrap_or("");
            if cmd_name == "new" {
                // Create a new topic by sending a message to a fresh topic id
                let new_topic_id = uuid::Uuid::new_v4().to_string();
                let welcome = format!("New topic '{}' created. The topic name is 'empty'.", new_topic_id);
                if let Err(e) = send_client.send_message(&new_topic_id, &welcome).await {
                    log(config, format!("create topic failed: {e}"));
                }
                let response = format!("Created topic: {}", new_topic_id);
                if let Err(e) = send_client.send_message(&msg.topic_id, &response).await {
                    log(config, format!("reply failed: {e}"));
                }
            } else {
                let response = handle_command(cmd, &bot_id, &config.server_addr);
                if let Err(e) = send_client.send_message(&msg.topic_id, &response).await {
                    log(config, format!("command reply failed: {e}"));
                }
            }
        } else if !is_default_topic {
            // Regular message on non-default topic → forward to composer
            let response = match call_composer(&mut composer, &mut sessions, &msg.topic_id, &msg.body) {
                Ok(r) => r,
                Err(e) => format!("[Error: {}]", e),
            };
            if let Err(e) = send_client.send_message(&msg.topic_id, &response).await {
                log(config, format!("send failed: {e}"));
            }
        }
    }
    Err("server closed stream".into())
}

fn start_composer() -> Result<ComposerSession, String> {
    let mut child = Command::new(COMPOSER_BIN)
        .arg("--headless")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn: {e}"))?;
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = BufReader::new(child.stdout.take().ok_or("no stdout")?);
    Ok(ComposerSession { stdin, stdout })
}

fn drain_initial_composer_events(composer: &mut ComposerSession) -> Result<(), String> {
    let mut buf = String::new();
    let mut saw_new_session = false;
    loop {
        buf.clear();
        match composer.stdout.read_line(&mut buf) {
            Ok(0) => return Err("composer closed stdout during drain".into()),
            Ok(_) => {}
            Err(e) => return Err(format!("read: {e}")),
        }
        let line = buf.trim();
        if line.is_empty() { continue; }
        if let Ok(event) = serde_json::from_str::<serde_json::Value>(line) {
            match event.get("type").and_then(|v| v.as_str()) {
                Some("new_session") => saw_new_session = true,
                Some("complete") if saw_new_session => break,
                _ => {}
            }
        }
    }
    Ok(())
}

fn call_composer(
    composer: &mut ComposerSession,
    sessions: &mut HashMap<String, String>,
    topic_id: &str,
    text: &str,
) -> Result<String, String> {
    let session_id = sessions.get(topic_id).cloned();
    let cmd = if let Some(sid) = session_id {
        serde_json::json!({"command":"/prompt","session_id":sid,"text":text})
    } else {
        serde_json::json!({"command":"/new","session_id":"","text":text})
    };

    let input = serde_json::to_string(&cmd).map_err(|e| format!("ser: {e}"))? + "\n";
    composer.stdin.write_all(input.as_bytes()).map_err(|e| format!("write: {e}"))?;
    composer.stdin.flush().map_err(|e| format!("flush: {e}"))?;

    let mut response = String::new();
    let mut our_session: Option<String> = None;
    let mut buf = String::new();
    loop {
        buf.clear();
        match composer.stdout.read_line(&mut buf) {
            Ok(0) => return Err("composer closed stdout".into()),
            Ok(_) => {}
            Err(e) => return Err(format!("read: {e}")),
        }
        let line = buf.trim();
        if line.is_empty() { continue; }

        if let Ok(event) = serde_json::from_str::<serde_json::Value>(line) {
            let event_type = event.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let sid = event.get("session_id").and_then(|v| v.as_str()).unwrap_or("");

            match event_type {
                "new_session" => {
                    if our_session.is_none() {
                        our_session = Some(sid.to_string());
                        sessions.insert(topic_id.to_string(), sid.to_string());
                    }
                }
                "user" | "thinking" => {
                    if our_session.is_none() && !sid.is_empty() {
                        our_session = Some(sid.to_string());
                    }
                }
                "delta" => {
                    if our_session.as_deref() == Some(sid) {
                        if let Some(text) = event.get("text").and_then(|v| v.as_str()) {
                            response.push_str(text);
                        }
                    }
                }
                "error" => {
                    if let Some(text) = event.get("text").and_then(|v| v.as_str()) {
                        response.push_str(&format!("[Error: {}]", text));
                    }
                }
                "complete" => {
                    if let Some(ref os) = our_session {
                        if os == sid && !response.is_empty() {
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if response.is_empty() { Err("empty response".into()) } else { Ok(response) }
}

fn handle_command(cmd: &str, bot_id: &str, server_addr: &str) -> String {
    let trimmed = cmd.trim_start();
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let name = parts.next().unwrap_or("").to_ascii_lowercase();
    let args = parts.next().unwrap_or("").trim().to_string();

    match name.as_str() {
        "" | "help" => {
            format!("Commands: !help, !ping, !status, !echo <text>, !id, !new")
        }
        "ping" => "pong".to_string(),
        "status" => {
            format!("bot={}; server={}", bot_id, server_addr)
        }
        "echo" => {
            if args.is_empty() {
                "Usage: !echo <text>".to_string()
            } else {
                args
            }
        }
        "id" | "whoami" => bot_id.to_string(),
        "new" => {
            // topic name defaults to "empty"
            format!("To create a new topic, send a message to a new topic id, e.g. via cli-client: cli-client send <bot-id> <new-topic-id> hello")
        }
        _ => format!("Unknown command `!{}`. Try !help", name),
    }
}

fn log(config: &BotConfig, message: impl AsRef<str>) {
    let line = format!("[{}] {}\n", unix_millis(), message.as_ref());
    eprint!("{line}");
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&config.log_path) {
        let _ = file.write_all(line.as_bytes());
    }
}

fn unix_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or_default()
}

impl BotConfig {
    fn from_env() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            server_addr: env_or("BOTCHAT_SERVER_ADDR", "127.0.0.1:7099".to_string()),
            server_public_key: req_env("BOTCHAT_SERVER_PUBLIC_KEY")?,
            identity_seed: match std::env::var("BOTCHAT_IDENTITY_SEED").ok() {
                Some(v) => {
                    let bytes = STANDARD.decode(v.trim())?;
                    let arr: [u8; 32] = bytes.as_slice().try_into().map_err(|_| "BOTCHAT_IDENTITY_SEED must be 32 bytes")?;
                    arr
                }
                None => {
                    eprintln!("BOTCHAT_IDENTITY_SEED not set; using ephemeral identity");
                    ChatClient::generate_identity_seed()
                }
            },
            account_id: {
                let v = env_or("BOTCHAT_ACCOUNT_ID", String::new());
                if v.is_empty() { None } else { Some(v) }
            },
            display_name: env_or("BOTCHAT_DISPLAY_NAME", "ComposerBot".to_string()),
            account_type: match env_or("BOTCHAT_ACCOUNT_TYPE", "".to_string()).as_str() {
                "user" => AccountType::User,
                _ => AccountType::Bot,
            },
            topic_id: env_or("BOTCHAT_TOPIC", "control".to_string()),
            control_topic_id: env_or("BOTCHAT_CONTROL_TOPIC", "control".to_string()),
            reconnect_delay_secs: env_or("BOTCHAT_RECONNECT_DELAY_SECS", "5".to_string())
                .parse::<u64>().unwrap_or(5).max(1),
            log_path: env_or("BOTCHAT_LOG_PATH", "/tmp/botchat-bot.log".to_string()),
        })
    }
}

fn req_env(name: &str) -> Result<String, Box<dyn Error>> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
        .ok_or_else(|| format!("{name} must be set").into())
}

fn env_or(name: &str, default: String) -> String {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or(default)
}
