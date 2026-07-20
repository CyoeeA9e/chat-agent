#[derive(Debug, Clone)]
pub struct Message {
    pub id: String,
    pub topic_id: String,
    pub target_bot_account_id: Option<String>,
    pub sender_account_id: String,
    pub body: String,
    pub created_at_ms: u64,
}
