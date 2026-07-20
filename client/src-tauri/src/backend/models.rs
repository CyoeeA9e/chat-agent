use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct UiAck {
    pub ok: bool,
    pub domain: &'static str,
    pub action: &'static str,
    pub message: String,
}

impl UiAck {
    pub fn ok(domain: &'static str, action: &'static str, message: impl Into<String>) -> Self {
        Self {
            ok: true,
            domain,
            action,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TopicToggleStub {
    pub id: String,
    pub collapsed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatedTopicStub {
    pub id: String,
    pub parent_topic_id: Option<String>,
    pub name: String,
    pub kind: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopicDto {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatedBotStub {
    pub id: String,
    pub account_id: Option<String>,
    pub name: String,
    pub initials: String,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BotCandidateDto {
    pub account_id: String,
    pub display_name: String,
    pub initials: String,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PickerStub {
    pub picker: &'static str,
    pub opened: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingBoolStub {
    pub key: String,
    pub value: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MessageDto {
    pub id: String,
    pub topic_id: String,
    pub sender_account_id: String,
    pub target_bot_account_id: Option<String>,
    pub author: String,
    pub role: Option<String>,
    pub time: String,
    pub content: String,
    pub reactions: Vec<String>,
    pub pending: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MessagePageDto {
    pub topic_id: String,
    pub messages: Vec<MessageDto>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatStatusDto {
    pub connected: bool,
    pub authenticated: bool,
    pub account_id: Option<String>,
    pub server_addr: Option<String>,
    pub message: String,
}

impl ChatStatusDto {
    pub fn disconnected(message: impl Into<String>) -> Self {
        Self {
            connected: false,
            authenticated: false,
            account_id: None,
            server_addr: None,
            message: message.into(),
        }
    }
}
