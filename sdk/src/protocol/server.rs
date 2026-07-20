use serde::{Deserialize, Serialize};

use super::dto::{
    AccountDto, ConnectChallengeDto, ConnectOkDto, CryptoHandshakeDto, EncryptedFrameDto, ErrorDto,
    MessageDto, MessagePageDto, SessionDto, SubscribeBotOkDto, TopicListDto, UserListDto,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerFrame {
    CryptoHandshakeOk(CryptoHandshakeDto),
    RegisterOk(AccountDto),
    ConnectChallenge(ConnectChallengeDto),
    ConnectOk(ConnectOkDto),
    LoginChallenge(super::dto::LoginChallengeDto),
    LoginOk(SessionDto),
    MessageCreated(MessageDto),
    MessagePage(MessagePageDto),
    TopicList(TopicListDto),
    SubscribeBotOk(SubscribeBotOkDto),
    UserList(UserListDto),
    Encrypted(EncryptedFrameDto),
    Error(ErrorDto),
    Pong,
}
