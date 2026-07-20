use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::account::AccountStore;
use crate::auth::{AuthService, ConnectService, RegistrationService};
use crate::config::ServerConfig;
use crate::crypto::CryptoService;
use crate::crypto::identity::ServerIdentity;
use crate::error::{Result, ServerError};
use crate::message::MessageService;
use crate::message::store::{MessageStore, validate_topic_id};
use crate::protocol::command::TextCommand;
use crate::protocol::dto::{
    AccountType, ErrorDto, ListMessagesRequest, ListTopicsRequest, LoginBeginRequest,
    LoginFinishRequest, RegisterRequest, SendMessageRequest, SubscribeBotOkDto,
    SubscribeBotRequest, TopicDto, TopicListDto, UserListDto,
};
use crate::protocol::{ClientFrame, ServerFrame};
use crate::server_control_bot::{
    SERVER_CONTROL_BOT_ACCOUNT_ID, ServerControlCommand, default_user_subscription,
    is_server_control_bot, parse_server_control_command, server_control_bot_user,
    static_control_response,
};
use crate::storage::SqliteDatabase;
use tokio::sync::broadcast;

#[derive(Debug, Clone)]
pub struct ChatServer {
    accounts: AccountStore,
    auth: AuthService,
    connect: ConnectService,
    crypto: CryptoService,
    messages: MessageService,
    online_accounts: Arc<Mutex<HashMap<String, usize>>>,
    registration: RegistrationService,
    event_tx: broadcast::Sender<ServerEvent>,
}

#[derive(Debug, Clone)]
pub struct FrameOutcome {
    pub frame: ServerFrame,
    pub authenticated_account_id: Option<String>,
    pub authenticated_account_type: Option<AccountType>,
    pub encrypted_session_id: Option<String>,
    pub subscribed_bot_account_id: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ServerEvent {
    MessageCreated(crate::protocol::dto::MessageDto),
}

impl FrameOutcome {
    fn new(frame: ServerFrame) -> Self {
        Self {
            frame,
            authenticated_account_id: None,
            authenticated_account_type: None,
            encrypted_session_id: None,
            subscribed_bot_account_id: None,
        }
    }

    fn authenticated(frame: ServerFrame, account_id: String, account_type: AccountType) -> Self {
        Self {
            authenticated_account_id: Some(account_id),
            authenticated_account_type: Some(account_type),
            subscribed_bot_account_id: default_subscription(account_type),
            ..Self::new(frame)
        }
    }

    fn subscribed(frame: ServerFrame, bot_account_id: String) -> Self {
        Self {
            subscribed_bot_account_id: Some(bot_account_id),
            ..Self::new(frame)
        }
    }
}

impl ChatServer {
    pub async fn new(config: ServerConfig) -> Result<Self> {
        let database = SqliteDatabase::open(&config.database).await?;

        Ok(Self::from_database(
            database,
            ServerIdentity::from_seed(config.server_identity_seed),
        ))
    }

    pub fn from_database(database: SqliteDatabase, server_identity: ServerIdentity) -> Self {
        let accounts = AccountStore::new(database.clone());
        let messages = MessageStore::new(database);

        Self::from_parts(accounts, messages, server_identity)
    }

    pub fn from_parts(
        accounts: AccountStore,
        messages: MessageStore,
        server_identity: ServerIdentity,
    ) -> Self {
        let registration = RegistrationService::new(accounts.clone());
        let auth = AuthService::new(accounts.clone());
        let messages = MessageService::new(messages);
        let connect = ConnectService::new(accounts.clone(), server_identity.public_key_bytes());
        let crypto = CryptoService::new(server_identity);

        Self {
            accounts,
            auth,
            connect,
            crypto,
            messages,
            online_accounts: Arc::new(Mutex::new(HashMap::new())),
            registration,
            event_tx: broadcast::channel(1024).0,
        }
    }

    pub fn mark_account_online(&self, account_id: &str) {
        let Ok(mut online_accounts) = self.online_accounts.lock() else {
            return;
        };

        *online_accounts.entry(account_id.to_string()).or_insert(0) += 1;
    }

    pub fn mark_account_offline(&self, account_id: &str) {
        let Ok(mut online_accounts) = self.online_accounts.lock() else {
            return;
        };

        let Some(count) = online_accounts.get_mut(account_id) else {
            return;
        };

        *count = count.saturating_sub(1);

        if *count == 0 {
            online_accounts.remove(account_id);
        }
    }

    fn account_online(&self, account_id: &str) -> bool {
        self.online_accounts
            .lock()
            .map(|online_accounts| online_accounts.contains_key(account_id))
            .unwrap_or(false)
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<ServerEvent> {
        self.event_tx.subscribe()
    }

    pub async fn encrypt_server_frame(
        &self,
        session_id: &str,
        frame: ServerFrame,
    ) -> Result<ServerFrame> {
        let plaintext_response = serde_json::to_vec(&frame)?;
        let encrypted = self
            .crypto
            .encrypt(session_id, &plaintext_response, session_id.as_bytes())
            .await?;

        Ok(ServerFrame::Encrypted(encrypted))
    }

    pub async fn handle_frame(
        &self,
        frame: ClientFrame,
        authenticated_account_id: Option<&str>,
    ) -> FrameOutcome {
        match self
            .handle_frame_result(frame, authenticated_account_id)
            .await
        {
            Ok(outcome) => outcome,
            Err(error) => FrameOutcome::new(ServerFrame::Error(error_to_dto(error))),
        }
    }

    async fn handle_frame_result(
        &self,
        frame: ClientFrame,
        authenticated_account_id: Option<&str>,
    ) -> Result<FrameOutcome> {
        match frame {
            ClientFrame::CryptoHandshake(request) => {
                let response = self.crypto.handshake(request).await?;

                Ok(FrameOutcome::new(ServerFrame::CryptoHandshakeOk(response)))
            }
            ClientFrame::Ping => Ok(FrameOutcome::new(ServerFrame::Pong)),
            ClientFrame::Encrypted(frame) => {
                let session_id = frame.session_id.clone();
                let plaintext = self
                    .crypto
                    .decrypt(&frame, frame.session_id.as_bytes())
                    .await?;
                let inner = serde_json::from_slice::<ClientFrame>(&plaintext)?;

                if matches!(inner, ClientFrame::Encrypted(_)) {
                    return Err(ServerError::InvalidRequest(
                        "nested encrypted frames are not supported".to_string(),
                    ));
                }

                let outcome = self
                    .handle_business_frame(inner, authenticated_account_id, true)
                    .await
                    .unwrap_or_else(|error| {
                        FrameOutcome::new(ServerFrame::Error(error_to_dto(error)))
                    });
                let authenticated_account_id = outcome.authenticated_account_id;
                let authenticated_account_type = outcome.authenticated_account_type;
                let subscribed_bot_account_id = outcome.subscribed_bot_account_id;
                let encrypted = self
                    .encrypt_server_frame(&session_id, outcome.frame)
                    .await?;

                Ok(FrameOutcome {
                    frame: encrypted,
                    authenticated_account_id,
                    authenticated_account_type,
                    encrypted_session_id: Some(session_id),
                    subscribed_bot_account_id,
                })
            }
            _ => Err(ServerError::InvalidRequest(
                "encrypted transport required".to_string(),
            )),
        }
    }

    async fn handle_business_frame(
        &self,
        frame: ClientFrame,
        authenticated_account_id: Option<&str>,
        encrypted: bool,
    ) -> Result<FrameOutcome> {
        match frame {
            ClientFrame::Register(request) => {
                require_encrypted(encrypted)?;
                let account = self.registration.register(request).await?;

                Ok(FrameOutcome::new(ServerFrame::RegisterOk(account)))
            }
            ClientFrame::LoginBegin(request) => {
                require_encrypted(encrypted)?;
                let challenge = self.auth.begin_login(request).await?;

                Ok(FrameOutcome::new(ServerFrame::LoginChallenge(challenge)))
            }
            ClientFrame::LoginFinish(request) => {
                require_encrypted(encrypted)?;
                let session = self.auth.finish_login(request).await?;
                let account_id = session.account_id.clone();
                let account_type = self.accounts.get_account(&account_id).await?.account_type;

                Ok(FrameOutcome::authenticated(
                    ServerFrame::LoginOk(session),
                    account_id,
                    account_type,
                ))
            }
            ClientFrame::SendMessage(request) => {
                require_encrypted(encrypted)?;
                let account_id = authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let message = self.send_and_broadcast_message(account_id, request).await?;

                Ok(FrameOutcome::new(ServerFrame::MessageCreated(message)))
            }
            ClientFrame::ListMessages(request) => {
                require_encrypted(encrypted)?;
                authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let page = self.messages.list(request).await?;

                Ok(FrameOutcome::new(ServerFrame::MessagePage(page)))
            }
            ClientFrame::ListTopics(request) => {
                require_encrypted(encrypted)?;
                authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let topics = self.list_topics(request).await?;

                Ok(FrameOutcome::new(ServerFrame::TopicList(TopicListDto {
                    topics,
                })))
            }
            ClientFrame::ListUsers(request) => {
                require_encrypted(encrypted)?;
                authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let mut users = self.accounts.list_accounts(request.limit).await?;

                self.apply_online_state(&mut users);
                let users = self.with_server_control_bot(users);

                Ok(FrameOutcome::new(ServerFrame::UserList(UserListDto {
                    users,
                })))
            }
            ClientFrame::SubscribeBot(request) => {
                require_encrypted(encrypted)?;
                let account_id = authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let bot_account_id = self.normalize_bot_subscription(account_id, request).await?;

                Ok(FrameOutcome::subscribed(
                    ServerFrame::SubscribeBotOk(SubscribeBotOkDto {
                        bot_account_id: bot_account_id.clone(),
                    }),
                    bot_account_id,
                ))
            }
            ClientFrame::Command(command) => {
                require_encrypted(encrypted)?;
                self.handle_text_command(command, authenticated_account_id)
                    .await
            }
            ClientFrame::Ping => Ok(FrameOutcome::new(ServerFrame::Pong)),
            ClientFrame::CryptoHandshake(_) | ClientFrame::Encrypted(_) => Err(
                ServerError::InvalidRequest("unexpected frame in plain handler".to_string()),
            ),
        }
    }

    async fn handle_text_command(
        &self,
        command: TextCommand,
        authenticated_account_id: Option<&str>,
    ) -> Result<FrameOutcome> {
        match command {
            TextCommand::Register {
                account_id,
                public_key,
                display_name,
                account_type,
            } => {
                let account = self
                    .registration
                    .register(RegisterRequest {
                        account_id,
                        display_name,
                        public_key,
                        account_type,
                    })
                    .await?;

                Ok(FrameOutcome::new(ServerFrame::RegisterOk(account)))
            }
            TextCommand::Connect {
                account_id,
                display_name,
                public_key,
                account_type,
            } => {
                let challenge = self
                    .connect
                    .begin_connect(crate::protocol::dto::ConnectRequest {
                        account_id,
                        display_name,
                        public_key,
                        account_type,
                    })
                    .await?;

                Ok(FrameOutcome::new(ServerFrame::ConnectChallenge(challenge)))
            }
            TextCommand::ConnectProof {
                challenge_id,
                signature,
            } => {
                let session = self
                    .connect
                    .finish_connect(crate::protocol::dto::ConnectProofRequest {
                        challenge_id,
                        signature,
                    })
                    .await?;
                let account_id = session.account_id.clone();
                let account_type = session.account_type;

                Ok(FrameOutcome::authenticated(
                    ServerFrame::ConnectOk(session),
                    account_id,
                    account_type,
                ))
            }
            TextCommand::Login { account_id } => {
                let challenge = self
                    .auth
                    .begin_login(LoginBeginRequest { account_id })
                    .await?;

                Ok(FrameOutcome::new(ServerFrame::LoginChallenge(challenge)))
            }
            TextCommand::Signature {
                challenge_id,
                signature,
            } => {
                let session = self
                    .auth
                    .finish_login(LoginFinishRequest {
                        challenge_id,
                        signature,
                    })
                    .await?;
                let account_id = session.account_id.clone();
                let account_type = self.accounts.get_account(&account_id).await?.account_type;

                Ok(FrameOutcome::authenticated(
                    ServerFrame::LoginOk(session),
                    account_id,
                    account_type,
                ))
            }
            TextCommand::PrivMsg {
                topic,
                target_bot_account_id,
                body,
            } => {
                let topic_id = normalize_topic(&topic)?;
                let account_id = authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let request = SendMessageRequest {
                    topic_id,
                    target_bot_account_id,
                    body,
                };

                let message = self.send_and_broadcast_message(account_id, request).await?;

                Ok(FrameOutcome::new(ServerFrame::MessageCreated(message)))
            }
            TextCommand::History {
                topic,
                target_bot_account_id,
                limit,
                before_message_id,
            } => {
                let topic_id = normalize_topic(&topic)?;
                authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let page = self
                    .messages
                    .list(ListMessagesRequest {
                        topic_id,
                        target_bot_account_id,
                        limit,
                        before_message_id,
                    })
                    .await?;

                Ok(FrameOutcome::new(ServerFrame::MessagePage(page)))
            }
            TextCommand::Topics {
                target_bot_account_id,
            } => {
                authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let topics = self
                    .list_topics(ListTopicsRequest {
                        target_bot_account_id,
                    })
                    .await?;

                Ok(FrameOutcome::new(ServerFrame::TopicList(TopicListDto {
                    topics,
                })))
            }
            TextCommand::SubscribeBot { bot_account_id } => {
                let account_id = authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let bot_account_id = self
                    .normalize_bot_subscription(account_id, SubscribeBotRequest { bot_account_id })
                    .await?;

                Ok(FrameOutcome::subscribed(
                    ServerFrame::SubscribeBotOk(SubscribeBotOkDto {
                        bot_account_id: bot_account_id.clone(),
                    }),
                    bot_account_id,
                ))
            }
            TextCommand::Users { limit } => {
                authenticated_account_id
                    .ok_or_else(|| ServerError::InvalidRequest("login required".to_string()))?;
                let mut users = self.accounts.list_accounts(limit).await?;

                self.apply_online_state(&mut users);
                let users = self.with_server_control_bot(users);

                Ok(FrameOutcome::new(ServerFrame::UserList(UserListDto {
                    users,
                })))
            }
            TextCommand::Ping { .. } => Ok(FrameOutcome::new(ServerFrame::Pong)),
        }
    }

    fn broadcast_message(&self, message: crate::protocol::dto::MessageDto) {
        let _ = self.event_tx.send(ServerEvent::MessageCreated(message));
    }

    async fn send_and_broadcast_message(
        &self,
        sender_account_id: &str,
        request: SendMessageRequest,
    ) -> Result<crate::protocol::dto::MessageDto> {
        self.validate_message_route(sender_account_id, &request)
            .await?;
        let message = self
            .messages
            .send(sender_account_id.to_string(), request)
            .await?;

        self.broadcast_message(message.clone());
        self.respond_to_server_control_message(&message).await?;

        Ok(message)
    }

    async fn respond_to_server_control_message(
        &self,
        message: &crate::protocol::dto::MessageDto,
    ) -> Result<()> {
        if message.target_bot_account_id.as_deref() != Some(SERVER_CONTROL_BOT_ACCOUNT_ID) {
            return Ok(());
        }

        let response_body = self.handle_server_control_message(message).await;
        let response = self
            .messages
            .send(
                SERVER_CONTROL_BOT_ACCOUNT_ID.to_string(),
                SendMessageRequest {
                    topic_id: message.topic_id.clone(),
                    target_bot_account_id: None,
                    body: response_body,
                },
            )
            .await?;

        self.broadcast_message(response);

        Ok(())
    }

    async fn handle_server_control_message(
        &self,
        message: &crate::protocol::dto::MessageDto,
    ) -> String {
        let command = parse_server_control_command(&message.body);

        match command {
            ServerControlCommand::CreateAccount(command) => {
                let account_type = command.account_type;
                match self
                    .registration
                    .register(RegisterRequest {
                        account_id: command.account_id,
                        display_name: command.display_name,
                        public_key: command.public_key,
                        account_type,
                    })
                    .await
                {
                    Ok(account) => format!(
                        "created {} account `{}` ({})",
                        account_type_name(account.account_type),
                        account.account_id,
                        account.display_name
                    ),
                    Err(error) => format!("create-account failed: {error}"),
                }
            }
            command => static_control_response(&command)
                .unwrap_or_else(|| "server control command produced no response".to_string()),
        }
    }

    async fn validate_message_route(
        &self,
        sender_account_id: &str,
        request: &SendMessageRequest,
    ) -> Result<()> {
        validate_topic_id(&request.topic_id)?;

        let sender = self.accounts.get_account(sender_account_id).await?;

        match (
            sender.account_type,
            request.target_bot_account_id.as_deref(),
        ) {
            (AccountType::User, Some(bot_account_id)) => {
                if is_server_control_bot(bot_account_id) {
                    return Ok(());
                }

                let target = self.accounts.get_account(bot_account_id).await?;

                if target.account_type == AccountType::Bot {
                    Ok(())
                } else {
                    Err(ServerError::InvalidRequest(
                        "target account is not a bot".to_string(),
                    ))
                }
            }
            (AccountType::User, None) => Err(ServerError::InvalidRequest(
                "user messages must target a bot".to_string(),
            )),
            (AccountType::Bot, None) => Ok(()),
            (AccountType::Bot, Some(_)) => Err(ServerError::InvalidRequest(
                "bot messages must not target another bot".to_string(),
            )),
        }
    }

    async fn normalize_bot_subscription(
        &self,
        subscriber_account_id: &str,
        request: SubscribeBotRequest,
    ) -> Result<String> {
        let subscriber = self.accounts.get_account(subscriber_account_id).await?;

        if subscriber.account_type != AccountType::User {
            return Err(ServerError::InvalidRequest(
                "only user accounts can subscribe to bots".to_string(),
            ));
        }

        if is_server_control_bot(&request.bot_account_id) {
            return Ok(request.bot_account_id);
        }

        let bot = self.accounts.get_account(&request.bot_account_id).await?;

        if bot.account_type != AccountType::Bot {
            return Err(ServerError::InvalidRequest(
                "only bot accounts can be subscribed".to_string(),
            ));
        }

        Ok(request.bot_account_id)
    }

    async fn list_topics(&self, request: ListTopicsRequest) -> Result<Vec<TopicDto>> {
        let bot_account_id = request.target_bot_account_id.trim();

        if bot_account_id.is_empty() {
            return Err(ServerError::InvalidRequest(
                "target_bot_account_id cannot be empty".to_string(),
            ));
        }

        if is_server_control_bot(bot_account_id) {
            return Ok(vec![TopicDto {
                id: "control".to_string(),
                name: "control".to_string(),
                kind: "control".to_string(),
            }]);
        }

        let bot = self.accounts.get_account(bot_account_id).await?;

        if bot.account_type != AccountType::Bot {
            return Err(ServerError::InvalidRequest(
                "topics can only be listed for bot accounts".to_string(),
            ));
        }

        self.messages.list_topics_for_bot(bot_account_id).await
    }

    fn apply_online_state(&self, users: &mut [crate::protocol::dto::UserDto]) {
        for user in users {
            user.online = self.account_online(&user.account_id);
        }
    }

    fn with_server_control_bot(
        &self,
        mut users: Vec<crate::protocol::dto::UserDto>,
    ) -> Vec<crate::protocol::dto::UserDto> {
        if !users
            .iter()
            .any(|user| user.account_id == SERVER_CONTROL_BOT_ACCOUNT_ID)
        {
            users.insert(0, server_control_bot_user());
        }

        users
    }
}

fn default_subscription(account_type: AccountType) -> Option<String> {
    (account_type == AccountType::User).then(default_user_subscription)
}

fn require_encrypted(encrypted: bool) -> Result<()> {
    if encrypted {
        Ok(())
    } else {
        Err(ServerError::InvalidRequest(
            "encrypted transport required".to_string(),
        ))
    }
}

fn normalize_topic(topic: &str) -> Result<String> {
    let topic = topic.strip_prefix('#').unwrap_or(topic).trim();

    if topic.is_empty() {
        Err(ServerError::InvalidRequest(
            "topic cannot be empty".to_string(),
        ))
    } else {
        Ok(topic.to_string())
    }
}

fn error_to_dto(error: ServerError) -> ErrorDto {
    ErrorDto {
        code: error.code().to_string(),
        message: error.to_string(),
    }
}

fn account_type_name(account_type: AccountType) -> &'static str {
    match account_type {
        AccountType::User => "user",
        AccountType::Bot => "bot",
    }
}
