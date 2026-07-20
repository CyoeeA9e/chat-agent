use std::time::{SystemTime, UNIX_EPOCH};

pub use botchat_sdk::client::IdentitySeed;

use botchat_sdk::ChatClient;
use botchat_sdk::client::ConnectConfig;
use botchat_sdk::protocol::dto::{
    AccountType, MessageDto as WireMessageDto, MessagePageDto as WireMessagePageDto,
    TopicDto as WireTopicDto,
};

use super::models::{
    BotCandidateDto, ChatStatusDto, MessageDto as GuiMessageDto,
    MessagePageDto as GuiMessagePageDto, TopicDto as GuiTopicDto,
};

pub struct ChatSession {
    client: ChatClient,
}

impl ChatSession {
    pub fn generate_identity_seed() -> IdentitySeed {
        ChatClient::generate_identity_seed()
    }

    pub fn account_id_from_identity_seed(identity_seed: IdentitySeed) -> String {
        ChatClient::account_id_from_identity_seed(identity_seed)
    }

    pub fn normalize_server_public_key(value: String) -> Result<String, String> {
        ChatClient::normalize_server_public_key(value).map_err(|error| error.to_string())
    }

    pub async fn connect(
        server_addr: String,
        server_public_key: String,
        account_id: Option<String>,
        display_name: String,
        identity_seed: IdentitySeed,
    ) -> Result<Self, String> {
        let client = ChatClient::connect(ConnectConfig {
            server_addr,
            server_public_key,
            identity_seed,
            account_id,
            display_name: Some(display_name),
            account_type: AccountType::User,
        })
        .await
        .map_err(|error| error.to_string())?;

        Ok(Self { client })
    }

    pub fn status(&self) -> ChatStatusDto {
        ChatStatusDto {
            connected: true,
            authenticated: true,
            account_id: Some(self.client.account_id().to_string()),
            server_addr: Some(self.client.server_addr().to_string()),
            message: format!(
                "connected to {} as {}",
                self.client.server_addr(),
                self.client.account_id()
            ),
        }
    }

    pub async fn send_message(
        &mut self,
        topic_id: String,
        target_bot_account_id: Option<String>,
        body: String,
    ) -> Result<GuiMessageDto, String> {
        let message = self
            .client
            .send_message_to_bot(&topic_id, &body, target_bot_account_id.as_deref())
            .await
            .map_err(|error| error.to_string())?;

        Ok(self.map_message(message))
    }

    pub async fn list_messages(
        &mut self,
        topic_id: String,
        target_bot_account_id: Option<String>,
        limit: usize,
        before_message_id: Option<String>,
    ) -> Result<GuiMessagePageDto, String> {
        let page = self
            .client
            .list_messages_for_bot(
                &topic_id,
                target_bot_account_id.as_deref(),
                limit,
                before_message_id,
            )
            .await
            .map_err(|error| error.to_string())?;

        Ok(self.map_page(page))
    }

    pub async fn list_bot_candidates(&mut self) -> Result<Vec<BotCandidateDto>, String> {
        let current_account_id = self.client.account_id().to_string();
        let users = self
            .client
            .list_users(Some(1000))
            .await
            .map_err(|error| error.to_string())?;

        Ok(users
            .users
            .into_iter()
            .filter(|user| {
                user.account_id != current_account_id && user.account_type == AccountType::Bot
            })
            .map(|user| BotCandidateDto {
                initials: bot_initials(&user.display_name),
                account_id: user.account_id,
                display_name: user.display_name,
                online: user.online,
            })
            .collect())
    }

    pub async fn list_topics(
        &mut self,
        bot_account_id: String,
    ) -> Result<Vec<GuiTopicDto>, String> {
        let topics = self
            .client
            .list_topics_for_bot(&bot_account_id)
            .await
            .map_err(|error| error.to_string())?;

        Ok(topics.topics.into_iter().map(map_topic).collect())
    }

    pub async fn subscribe_bot(&mut self, bot_account_id: String) -> Result<(), String> {
        self.client
            .subscribe_bot(&bot_account_id)
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    pub async fn next_message(&mut self) -> Result<Option<GuiMessageDto>, String> {
        let Some(message) = self
            .client
            .next_message()
            .await
            .map_err(|error| error.to_string())?
        else {
            return Ok(None);
        };

        Ok(Some(self.map_message(message)))
    }

    fn map_page(&self, page: WireMessagePageDto) -> GuiMessagePageDto {
        GuiMessagePageDto {
            topic_id: page.topic_id,
            messages: page
                .messages
                .into_iter()
                .map(|message| self.map_message(message))
                .collect(),
            has_more: page.has_more,
        }
    }

    fn map_message(&self, message: WireMessageDto) -> GuiMessageDto {
        GuiMessageDto {
            id: message.id,
            topic_id: message.topic_id,
            sender_account_id: message.sender_account_id.clone(),
            target_bot_account_id: message.target_bot_account_id,
            author: if message.sender_account_id == self.client.account_id() {
                "You".to_string()
            } else {
                message.sender_account_id
            },
            role: None,
            time: format_message_time(message.created_at_ms),
            content: message.body,
            reactions: Vec::new(),
            pending: false,
        }
    }
}

fn map_topic(topic: WireTopicDto) -> GuiTopicDto {
    GuiTopicDto {
        id: topic.id,
        name: topic.name,
        kind: topic.kind,
    }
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

fn format_message_time(created_at_ms: u64) -> String {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(created_at_ms);
    let age_ms = now_ms.saturating_sub(created_at_ms);

    if age_ms < 60_000 {
        "Just now".to_string()
    } else if age_ms < 3_600_000 {
        format!("{}m ago", age_ms / 60_000)
    } else if age_ms < 86_400_000 {
        format!("{}h ago", age_ms / 3_600_000)
    } else {
        format!("{}d ago", age_ms / 86_400_000)
    }
}

#[cfg(test)]
mod tests {
    use botchat_sdk::protocol::dto::AccountType;
    use botchat_sdk::{ChatClient, ConnectConfig};
    use botchat_server::ChatServer;
    use botchat_server::config::{DatabaseConfig, ServerConfig};
    use botchat_server::crypto::identity::ServerIdentity;
    use botchat_server::transport::session::handle_connection;
    use tokio::net::TcpListener;

    use super::ChatSession;

    #[tokio::test]
    async fn sdk_client_connects_twice_sends_and_lists_messages_over_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = ChatServer::new(ServerConfig {
            listen_addr: addr,
            database: DatabaseConfig::InMemory,
            server_identity_seed: [42; 32],
        })
        .await
        .unwrap();
        let server_task = tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let server = server.clone();

                tokio::spawn(async move {
                    let _ = handle_connection(stream, server).await;
                });
            }
        });
        let identity_seed = ChatSession::generate_identity_seed();
        let server_public_key = ServerIdentity::from_seed([42; 32]).public_key_base64();
        let session = ChatSession::connect(
            addr.to_string(),
            server_public_key.clone(),
            Some("tauri_smoke".to_string()),
            "Tauri Smoke".to_string(),
            identity_seed,
        )
        .await
        .unwrap();
        drop(session);

        let mut session = ChatSession::connect(
            addr.to_string(),
            server_public_key.clone(),
            Some("tauri_smoke".to_string()),
            "Tauri Smoke".to_string(),
            identity_seed,
        )
        .await
        .unwrap();
        let candidate_session = ChatClient::connect(ConnectConfig {
            server_addr: addr.to_string(),
            server_public_key,
            identity_seed: [24; 32],
            account_id: Some("candidate_bot".to_string()),
            display_name: Some("Candidate Bot".to_string()),
            account_type: AccountType::Bot,
        })
        .await
        .unwrap();
        drop(candidate_session);
        let created = session
            .send_message(
                "general".to_string(),
                Some("candidate_bot".to_string()),
                "hello from tauri smoke".to_string(),
            )
            .await
            .unwrap();

        assert_eq!(created.topic_id, "general");
        assert_eq!(created.content, "hello from tauri smoke");

        let page = session
            .list_messages(
                "general".to_string(),
                Some("candidate_bot".to_string()),
                10,
                None,
            )
            .await
            .unwrap();

        assert!(
            page.messages
                .iter()
                .any(|message| message.content == "hello from tauri smoke")
        );

        let candidates = session.list_bot_candidates().await.unwrap();

        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.account_id == "candidate_bot")
        );
        assert!(
            !candidates
                .iter()
                .any(|candidate| candidate.account_id == "tauri_smoke")
        );

        server_task.abort();
    }
}
