use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum TextCommand {
    Register {
        account_id: String,
        public_key: String,
        display_name: String,
        #[serde(default)]
        account_type: super::dto::AccountType,
    },
    Connect {
        account_id: Option<String>,
        display_name: Option<String>,
        public_key: String,
        #[serde(default)]
        account_type: super::dto::AccountType,
    },
    ConnectProof {
        challenge_id: String,
        signature: String,
    },
    Login {
        account_id: String,
    },
    Signature {
        challenge_id: String,
        signature: String,
    },
    PrivMsg {
        topic: String,
        target_bot_account_id: Option<String>,
        body: String,
    },
    History {
        topic: String,
        target_bot_account_id: Option<String>,
        limit: Option<usize>,
        before_message_id: Option<String>,
    },
    Topics {
        target_bot_account_id: String,
    },
    SubscribeBot {
        bot_account_id: String,
    },
    Users {
        limit: Option<usize>,
    },
    Ping {
        token: Option<String>,
    },
}
