use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    User,
    Bot,
}

impl Default for AccountType {
    fn default() -> Self {
        Self::User
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegisterRequest {
    pub account_id: String,
    pub display_name: String,
    pub public_key: String,
    #[serde(default)]
    pub account_type: AccountType,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AccountDto {
    pub account_id: String,
    pub display_name: String,
    pub account_type: AccountType,
    pub primary_key_fingerprint: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoginBeginRequest {
    pub account_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoginChallengeDto {
    pub challenge_id: String,
    pub account_id: String,
    pub challenge: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoginFinishRequest {
    pub challenge_id: String,
    pub signature: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConnectRequest {
    pub account_id: Option<String>,
    pub display_name: Option<String>,
    pub public_key: String,
    #[serde(default)]
    pub account_type: AccountType,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConnectProofRequest {
    pub challenge_id: String,
    pub signature: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConnectChallengeDto {
    pub challenge_id: String,
    pub account_id: String,
    pub challenge: String,
    pub account_exists: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConnectOkDto {
    pub session_id: String,
    pub account_id: String,
    pub account_type: AccountType,
    pub created: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SessionDto {
    pub session_id: String,
    pub account_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CryptoHandshakeRequest {
    pub client_ephemeral_public_key: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CryptoHandshakeDto {
    pub session_id: String,
    pub server_identity_public_key: String,
    pub server_ephemeral_public_key: String,
    pub server_signature: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EncryptedFrameDto {
    pub session_id: String,
    pub nonce: String,
    pub ciphertext: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SendMessageRequest {
    pub topic_id: String,
    pub target_bot_account_id: Option<String>,
    pub body: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ListMessagesRequest {
    pub topic_id: String,
    pub target_bot_account_id: Option<String>,
    pub limit: Option<usize>,
    pub before_message_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ListTopicsRequest {
    pub target_bot_account_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TopicDto {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TopicListDto {
    pub topics: Vec<TopicDto>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SubscribeBotRequest {
    pub bot_account_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SubscribeBotOkDto {
    pub bot_account_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ListUsersRequest {
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UserDto {
    pub account_id: String,
    pub display_name: String,
    pub account_type: AccountType,
    pub created_at_ms: u64,
    pub online: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UserListDto {
    pub users: Vec<UserDto>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MessageDto {
    pub id: String,
    pub topic_id: String,
    pub target_bot_account_id: Option<String>,
    pub sender_account_id: String,
    pub body: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MessagePageDto {
    pub topic_id: String,
    pub messages: Vec<MessageDto>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ErrorDto {
    pub code: String,
    pub message: String,
}
