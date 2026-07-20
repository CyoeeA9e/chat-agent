use crate::error::Result;
use crate::message::store::MessageStore;
use crate::protocol::dto::{
    ListMessagesRequest, MessageDto, MessagePageDto, SendMessageRequest, TopicDto,
};

#[derive(Debug, Clone)]
pub struct MessageService {
    store: MessageStore,
}

impl MessageService {
    pub fn new(store: MessageStore) -> Self {
        Self { store }
    }

    pub async fn send(
        &self,
        sender_account_id: String,
        request: SendMessageRequest,
    ) -> Result<MessageDto> {
        self.store
            .append(
                request.topic_id,
                request.target_bot_account_id,
                sender_account_id,
                request.body,
            )
            .await
    }

    pub async fn list(&self, request: ListMessagesRequest) -> Result<MessagePageDto> {
        self.store
            .list(
                request.topic_id,
                request.target_bot_account_id,
                request.limit,
                request.before_message_id,
            )
            .await
    }

    pub async fn list_topics_for_bot(&self, target_bot_account_id: &str) -> Result<Vec<TopicDto>> {
        self.store.list_topics_for_bot(target_bot_account_id).await
    }
}
