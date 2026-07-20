use std::env;
use std::error::Error;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use botchat_sdk::client::IdentitySeed;
use botchat_sdk::protocol::dto::MessageDto;
use botchat_sdk::{ChatClient, ConnectConfig};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: cli-client <command> [args...]");
        eprintln!();
        eprintln!("Commands:");
        eprintln!("  send <bot-id> [topic] <text>   Send a message (topic defaults to 'control')");
        eprintln!("  list <topic> [limit]           List messages in a topic");
        eprintln!("  users [limit]                  List users");
        return Ok(());
    }

    let server_addr = env::var("BOTCHAT_SERVER_ADDR").unwrap_or_else(|_| "127.0.0.1:7099".to_string());
    let server_pubkey = env::var("BOTCHAT_SERVER_PUBLIC_KEY")
        .map_err(|_| "BOTCHAT_SERVER_PUBLIC_KEY must be set")?;
    let identity_seed: IdentitySeed = match env::var("BOTCHAT_IDENTITY_SEED").ok() {
        Some(v) => {
            let bytes = STANDARD.decode(v.trim())?;
            bytes.as_slice().try_into().map_err(|_| "BOTCHAT_IDENTITY_SEED must be 32 bytes")?
        }
        None => {
            eprintln!("BOTCHAT_IDENTITY_SEED not set; using ephemeral identity");
            ChatClient::generate_identity_seed()
        }
    };
    let display_name = env::var("BOTCHAT_DISPLAY_NAME").unwrap_or_else(|_| "CLI".to_string());

    let mut client = ChatClient::connect(ConnectConfig {
        server_addr,
        server_public_key: server_pubkey,
        identity_seed,
        account_id: None,
        display_name: Some(display_name),
        account_type: botchat_sdk::protocol::dto::AccountType::User,
    }).await?;

    println!("Connected as: {}", client.account_id());

    match args[1].as_str() {
        "send" => {
            if args.len() < 4 {
                eprintln!("Usage: cli-client send <bot-id> [topic] <text>");
                return Ok(());
            }
            let bot_id = &args[2];
            let (topic, text) = if args.len() >= 5 {
                (args[3].clone(), args[4..].join(" "))
            } else {
                ("default".to_string(), args[3..].join(" "))
            };
            let msg = client.send_message_to_bot(&topic, &text, Some(bot_id)).await?;
            println!("Sent: id={}", msg.id);
        }
        "list" => {
            let topic = args.get(2).map(|s| s.as_str()).unwrap_or("control");
            let limit = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(10);
            let page = client.list_messages(topic, limit, None).await?;
            println!("Messages in '{}' ({}):", topic, page.messages.len());
            for msg in &page.messages {
                print_message(msg);
            }
        }
        "users" => {
            let limit = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
            let users = client.list_users(Some(limit)).await?;
            println!("Users:");
            for u in &users.users {
                println!("  {} | {} ({:?})", u.account_id, u.display_name, u.account_type);
            }
        }
        _ => {
            eprintln!("Unknown command: {}", args[1]);
        }
    }

    Ok(())
}

fn print_message(msg: &MessageDto) {
    println!("  [{}] {}: {}", msg.id, msg.sender_account_id, msg.body);
}
