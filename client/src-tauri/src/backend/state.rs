use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use tokio::sync::Mutex as AsyncMutex;

use super::chat_client::ChatSession;
use super::models::{BotCandidateDto, ChatStatusDto, MessageDto, MessagePageDto, TopicDto};

pub struct BackendState {
    ui: Mutex<UiState>,
    chat: AsyncMutex<Option<ChatSession>>,
    message_subscriptions: Mutex<MessageSubscriptionState>,
}

impl Default for BackendState {
    fn default() -> Self {
        Self {
            ui: Mutex::new(UiState::default()),
            chat: AsyncMutex::new(None),
            message_subscriptions: Mutex::new(MessageSubscriptionState::default()),
        }
    }
}

impl BackendState {
    pub fn with_ui<R>(&self, action: impl FnOnce(&mut UiState) -> R) -> Result<R, String> {
        let mut ui = self
            .ui
            .lock()
            .map_err(|_| "backend UI state lock was poisoned".to_string())?;

        Ok(action(&mut ui))
    }

    pub async fn chat_status(&self) -> ChatStatusDto {
        self.chat
            .lock()
            .await
            .as_ref()
            .map(ChatSession::status)
            .unwrap_or_else(|| ChatStatusDto::disconnected("not connected"))
    }

    pub async fn replace_chat_session(&self, session: ChatSession) -> ChatStatusDto {
        let status = session.status();

        self.reset_message_subscriptions();
        *self.chat.lock().await = Some(session);

        status
    }

    pub async fn list_chat_messages(
        &self,
        topic_id: String,
        target_bot_account_id: Option<String>,
        limit: usize,
        before_message_id: Option<String>,
    ) -> Result<Option<MessagePageDto>, String> {
        let mut chat = self.chat.lock().await;
        let Some(session) = chat.as_mut() else {
            return Ok(None);
        };

        session
            .list_messages(topic_id, target_bot_account_id, limit, before_message_id)
            .await
            .map(Some)
    }

    pub async fn send_chat_message(
        &self,
        topic_id: String,
        target_bot_account_id: Option<String>,
        content: String,
    ) -> Result<Option<MessageDto>, String> {
        let mut chat = self.chat.lock().await;
        let Some(session) = chat.as_mut() else {
            return Ok(None);
        };

        session
            .send_message(topic_id, target_bot_account_id, content)
            .await
            .map(Some)
    }

    pub async fn list_bot_candidates(&self) -> Result<Vec<BotCandidateDto>, String> {
        let mut chat = self.chat.lock().await;
        let Some(session) = chat.as_mut() else {
            return Ok(Vec::new());
        };

        session.list_bot_candidates().await
    }

    pub async fn list_chat_topics(&self, bot_account_id: String) -> Result<Vec<TopicDto>, String> {
        let mut chat = self.chat.lock().await;
        let Some(session) = chat.as_mut() else {
            return Ok(Vec::new());
        };

        session.list_topics(bot_account_id).await
    }

    pub fn claim_bot_subscription(&self, bot_account_id: &str) -> Result<Option<u64>, String> {
        let mut subscriptions = self
            .message_subscriptions
            .lock()
            .map_err(|_| "message subscription state lock was poisoned".to_string())?;

        if subscriptions
            .bot_account_ids
            .insert(bot_account_id.to_string())
        {
            Ok(Some(subscriptions.generation))
        } else {
            Ok(None)
        }
    }

    pub fn message_subscription_active(
        &self,
        generation: u64,
        bot_account_id: &str,
    ) -> Result<bool, String> {
        let subscriptions = self
            .message_subscriptions
            .lock()
            .map_err(|_| "message subscription state lock was poisoned".to_string())?;

        Ok(subscriptions.generation == generation
            && subscriptions.bot_account_ids.contains(bot_account_id))
    }

    fn reset_message_subscriptions(&self) {
        if let Ok(mut subscriptions) = self.message_subscriptions.lock() {
            subscriptions.generation = subscriptions.generation.wrapping_add(1);
            subscriptions.bot_account_ids.clear();
        }
    }
}

#[derive(Debug)]
pub(crate) struct UiState {
    pub selected_bot_id: Option<String>,
    pub selected_topic_id: Option<String>,
    pub collapsed_topics: HashSet<String>,
    pub settings_open: bool,
    pub active_settings_section: String,
    pub message_draft: String,
    pub search_query: String,
    pub notifications_muted: bool,
    pub compact_message_layout: bool,
    pub markdown_preview: bool,
    pub last_action: Option<String>,
    pub messages_by_topic: HashMap<String, Vec<MessageDto>>,
    pub created_topic_count: u64,
    pub created_bot_count: u64,
}

#[derive(Debug, Default)]
struct MessageSubscriptionState {
    generation: u64,
    bot_account_ids: HashSet<String>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            selected_bot_id: None,
            selected_topic_id: None,
            collapsed_topics: HashSet::new(),
            settings_open: false,
            active_settings_section: "my-account".to_string(),
            message_draft: String::new(),
            search_query: String::new(),
            notifications_muted: false,
            compact_message_layout: true,
            markdown_preview: false,
            last_action: None,
            messages_by_topic: HashMap::new(),
            created_topic_count: 0,
            created_bot_count: 0,
        }
    }
}
