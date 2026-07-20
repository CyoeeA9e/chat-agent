use std::collections::HashSet;

use tokio::io::BufReader;
use tokio::net::TcpStream;
use tokio::sync::broadcast;

use crate::error::Result;
use crate::protocol::dto::AccountType;
use crate::server::{ChatServer, ServerEvent};
use crate::transport::frame::{read_client_frame, write_server_frame};

pub async fn handle_connection(stream: TcpStream, server: ChatServer) -> Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut authenticated_account_id: Option<String> = None;
    let mut authenticated_account_type: Option<AccountType> = None;
    let mut encrypted_session_id: Option<String> = None;
    let mut subscribed_bot_account_ids = HashSet::new();
    let mut events = server.subscribe_events();

    let result = async {
        loop {
            tokio::select! {
                frame = read_client_frame(&mut reader) => {
                    let Some(frame) = frame? else {
                        break;
                    };
                    let outcome = server
                        .handle_frame(frame, authenticated_account_id.as_deref())
                        .await;

                    if let Some(session_id) = outcome.encrypted_session_id.as_deref() {
                        encrypted_session_id = Some(session_id.to_string());
                    }

                    if let Some(account_id) = outcome.authenticated_account_id {
                        if authenticated_account_id.as_deref() != Some(account_id.as_str()) {
                            if let Some(previous_account_id) = authenticated_account_id.replace(account_id)
                            {
                                server.mark_account_offline(&previous_account_id);
                            }

                            if let Some(account_id) = authenticated_account_id.as_deref() {
                                server.mark_account_online(account_id);
                            }
                        }
                    }

                    if let Some(account_type) = outcome.authenticated_account_type {
                        authenticated_account_type = Some(account_type);
                    }

                    if let Some(bot_account_id) = outcome.subscribed_bot_account_id {
                        subscribed_bot_account_ids.insert(bot_account_id);
                    }

                    write_server_frame(&mut writer, &outcome.frame).await?;
                }
                event = events.recv() => {
                    let event = match event {
                        Ok(event) => event,
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    };

                    let Some(session_id) = encrypted_session_id.as_deref() else {
                        continue;
                    };

                    let Some(frame) = subscribed_event_frame(
                        event,
                        authenticated_account_id.as_deref(),
                        authenticated_account_type,
                        &subscribed_bot_account_ids,
                    ) else {
                        continue;
                    };

                    let encrypted = server.encrypt_server_frame(session_id, frame).await?;
                    write_server_frame(&mut writer, &encrypted).await?;
                }
            }
        }

        Ok(())
    }
    .await;

    if let Some(account_id) = authenticated_account_id {
        server.mark_account_offline(&account_id);
    }

    result
}

fn subscribed_event_frame(
    event: ServerEvent,
    authenticated_account_id: Option<&str>,
    authenticated_account_type: Option<AccountType>,
    subscribed_bot_account_ids: &HashSet<String>,
) -> Option<crate::protocol::ServerFrame> {
    match event {
        ServerEvent::MessageCreated(message) => match authenticated_account_type {
            Some(AccountType::Bot) => message
                .target_bot_account_id
                .as_deref()
                .is_some_and(|bot_account_id| Some(bot_account_id) == authenticated_account_id)
                .then_some(crate::protocol::ServerFrame::MessageCreated(message)),
            Some(AccountType::User) => {
                let sender_is_subscribed_bot =
                    subscribed_bot_account_ids.contains(&message.sender_account_id);
                let target_is_subscribed_bot =
                    message
                        .target_bot_account_id
                        .as_ref()
                        .is_some_and(|bot_account_id| {
                            subscribed_bot_account_ids.contains(bot_account_id)
                        });

                (sender_is_subscribed_bot || target_is_subscribed_bot)
                    .then_some(crate::protocol::ServerFrame::MessageCreated(message))
            }
            None => None,
        },
    }
}
