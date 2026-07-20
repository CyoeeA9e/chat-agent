use serde::{Deserialize, Serialize};

use super::command::TextCommand;
use super::dto::{
    CryptoHandshakeRequest, EncryptedFrameDto, ListMessagesRequest, ListTopicsRequest,
    ListUsersRequest, LoginBeginRequest, LoginFinishRequest, RegisterRequest, SendMessageRequest,
    SubscribeBotRequest,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientFrame {
    CryptoHandshake(CryptoHandshakeRequest),
    Register(RegisterRequest),
    LoginBegin(LoginBeginRequest),
    LoginFinish(LoginFinishRequest),
    SendMessage(SendMessageRequest),
    ListMessages(ListMessagesRequest),
    ListTopics(ListTopicsRequest),
    ListUsers(ListUsersRequest),
    SubscribeBot(SubscribeBotRequest),
    Command(TextCommand),
    Encrypted(EncryptedFrameDto),
    Ping,
}
