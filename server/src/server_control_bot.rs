use crate::protocol::dto::{AccountType, UserDto};

pub const SERVER_CONTROL_BOT_ACCOUNT_ID: &str = "server";
pub const SERVER_CONTROL_BOT_DISPLAY_NAME: &str = "Server";

pub fn is_server_control_bot(account_id: &str) -> bool {
    account_id == SERVER_CONTROL_BOT_ACCOUNT_ID
}

pub fn server_control_bot_user() -> UserDto {
    UserDto {
        account_id: SERVER_CONTROL_BOT_ACCOUNT_ID.to_string(),
        display_name: SERVER_CONTROL_BOT_DISPLAY_NAME.to_string(),
        account_type: AccountType::Bot,
        created_at_ms: 0,
        online: true,
    }
}

pub fn default_user_subscription() -> String {
    SERVER_CONTROL_BOT_ACCOUNT_ID.to_string()
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServerControlCommand {
    Help,
    Ping,
    Status,
    Id,
    CreateAccount(CreateAccountCommand),
    Invalid(String),
    Unknown(String),
    NotCommand,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CreateAccountCommand {
    pub account_id: String,
    pub display_name: String,
    pub public_key: String,
    pub account_type: AccountType,
}

pub fn parse_server_control_command(body: &str) -> ServerControlCommand {
    let Some(command) = parse_command(body) else {
        return ServerControlCommand::NotCommand;
    };

    match command.name.as_str() {
        "" | "help" => ServerControlCommand::Help,
        "ping" => ServerControlCommand::Ping,
        "status" => ServerControlCommand::Status,
        "id" | "whoami" => ServerControlCommand::Id,
        "create-account" | "createaccount" => parse_create_account(command.args),
        "create-bot" | "createbot" => parse_create_typed_account(AccountType::Bot, command.args),
        "create-user" | "createuser" => parse_create_typed_account(AccountType::User, command.args),
        _ => ServerControlCommand::Unknown(command.name),
    }
}

pub fn static_control_response(command: &ServerControlCommand) -> Option<String> {
    Some(match command {
        ServerControlCommand::Help => help_text().to_string(),
        ServerControlCommand::Ping => "pong".to_string(),
        ServerControlCommand::Status => "server=online".to_string(),
        ServerControlCommand::Id => format!("server bot account: {SERVER_CONTROL_BOT_ACCOUNT_ID}"),
        ServerControlCommand::Invalid(message) => message.clone(),
        ServerControlCommand::Unknown(command) => {
            format!("Unknown server command `{command}`. Try !help")
        }
        ServerControlCommand::NotCommand => {
            "Server control commands must start with `!`. Try `!help`.".to_string()
        }
        ServerControlCommand::CreateAccount(_) => return None,
    })
}

fn help_text() -> &'static str {
    "Commands: !help, !ping, !status, !id, !create-account <user|bot> <account_id> <public_key> [display name], !create-bot <account_id> <public_key> [display name], !create-user <account_id> <public_key> [display name]"
}

struct ParsedCommand<'a> {
    name: String,
    args: &'a str,
}

fn parse_command(body: &str) -> Option<ParsedCommand<'_>> {
    let trimmed = body.trim();
    let rest = trimmed.strip_prefix('!')?.trim();
    let mut parts = rest.splitn(2, char::is_whitespace);
    let name = parts.next().unwrap_or_default().to_ascii_lowercase();
    let args = parts.next().unwrap_or_default().trim();

    Some(ParsedCommand { name, args })
}

fn parse_create_account(args: &str) -> ServerControlCommand {
    let mut parts = args.splitn(4, char::is_whitespace);
    let Some(account_type) = parts.next().filter(|value| !value.is_empty()) else {
        return ServerControlCommand::Invalid(create_account_usage());
    };
    let Some(account_id) = parts.next().filter(|value| !value.is_empty()) else {
        return ServerControlCommand::Invalid(create_account_usage());
    };
    let Some(public_key) = parts.next().filter(|value| !value.is_empty()) else {
        return ServerControlCommand::Invalid(create_account_usage());
    };
    let Some(account_type) = parse_account_type(account_type) else {
        return ServerControlCommand::Invalid(
            "account type must be `user` or `bot`. Usage: !create-account <user|bot> <account_id> <public_key> [display name]".to_string(),
        );
    };
    let display_name = display_name_or_account_id(parts.next(), account_id);

    ServerControlCommand::CreateAccount(CreateAccountCommand {
        account_id: account_id.to_string(),
        display_name,
        public_key: public_key.to_string(),
        account_type,
    })
}

fn parse_create_typed_account(account_type: AccountType, args: &str) -> ServerControlCommand {
    let mut parts = args.splitn(3, char::is_whitespace);
    let Some(account_id) = parts.next().filter(|value| !value.is_empty()) else {
        return ServerControlCommand::Invalid(create_typed_account_usage(account_type));
    };
    let Some(public_key) = parts.next().filter(|value| !value.is_empty()) else {
        return ServerControlCommand::Invalid(create_typed_account_usage(account_type));
    };
    let display_name = display_name_or_account_id(parts.next(), account_id);

    ServerControlCommand::CreateAccount(CreateAccountCommand {
        account_id: account_id.to_string(),
        display_name,
        public_key: public_key.to_string(),
        account_type,
    })
}

fn parse_account_type(value: &str) -> Option<AccountType> {
    match value.to_ascii_lowercase().as_str() {
        "user" => Some(AccountType::User),
        "bot" => Some(AccountType::Bot),
        _ => None,
    }
}

fn display_name_or_account_id(value: Option<&str>, account_id: &str) -> String {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(account_id)
        .to_string()
}

fn create_account_usage() -> String {
    "Usage: !create-account <user|bot> <account_id> <public_key> [display name]".to_string()
}

fn create_typed_account_usage(account_type: AccountType) -> String {
    match account_type {
        AccountType::User => "Usage: !create-user <account_id> <public_key> [display name]",
        AccountType::Bot => "Usage: !create-bot <account_id> <public_key> [display name]",
    }
    .to_string()
}
