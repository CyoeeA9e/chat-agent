use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use botchat_server::ChatServer;
use botchat_server::config::{DatabaseConfig, ServerConfig};
use botchat_server::crypto::CryptoService;
use botchat_server::crypto::handshake::{
    connect_signature_message, derive_transport_key, handshake_signature_message,
};
use botchat_server::message::MessageService;
use botchat_server::message::store::MessageStore;
use botchat_server::protocol::command::TextCommand;
use botchat_server::protocol::dto::{
    AccountType, CryptoHandshakeRequest, EncryptedFrameDto, ListMessagesRequest, LoginBeginRequest,
    LoginFinishRequest, RegisterRequest, SendMessageRequest,
};
use botchat_server::protocol::{ClientFrame, ServerFrame};
use botchat_server::server_control_bot::SERVER_CONTROL_BOT_ACCOUNT_ID;
use botchat_server::storage::SqliteDatabase;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng as AeadOsRng};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand_core::OsRng;
use uuid::Uuid;
use x25519_dalek::{EphemeralSecret, PublicKey};

const SERVER_IDENTITY_SEED: [u8; 32] = [3; 32];

struct TestEncryptedClient {
    session_id: String,
    key: [u8; 32],
}

impl TestEncryptedClient {
    async fn connect(server: &ChatServer) -> Self {
        let server_signing_key = SigningKey::from_bytes(&SERVER_IDENTITY_SEED);
        let trusted_server_key = VerifyingKey::from(&server_signing_key);
        let client_secret = EphemeralSecret::random_from_rng(OsRng);
        let client_public = PublicKey::from(&client_secret);
        let handshake = server
            .handle_frame(
                ClientFrame::CryptoHandshake(CryptoHandshakeRequest {
                    client_ephemeral_public_key: STANDARD.encode(client_public.as_bytes()),
                }),
                None,
            )
            .await;
        let ServerFrame::CryptoHandshakeOk(handshake) = handshake.frame else {
            panic!("expected crypto handshake response");
        };
        let server_identity_public_key = STANDARD
            .decode(&handshake.server_identity_public_key)
            .unwrap();

        assert_eq!(
            server_identity_public_key,
            trusted_server_key.to_bytes().to_vec()
        );

        let server_public_bytes = STANDARD
            .decode(&handshake.server_ephemeral_public_key)
            .unwrap();
        let server_public_bytes: [u8; 32] = server_public_bytes.try_into().unwrap();
        let server_public = PublicKey::from(server_public_bytes);
        let signature =
            Signature::from_slice(&STANDARD.decode(&handshake.server_signature).unwrap()).unwrap();
        let signature_message = handshake_signature_message(
            &handshake.session_id,
            client_public.as_bytes(),
            server_public.as_bytes(),
        );

        trusted_server_key
            .verify(&signature_message, &signature)
            .unwrap();

        let shared_secret = client_secret.diffie_hellman(&server_public);
        let key = derive_transport_key(shared_secret.as_bytes()).unwrap();

        Self {
            session_id: handshake.session_id,
            key,
        }
    }

    fn encrypt(&self, frame: &ClientFrame) -> ClientFrame {
        let plaintext = serde_json::to_vec(frame).unwrap();
        let aead = XChaCha20Poly1305::new_from_slice(&self.key).unwrap();
        let nonce = XChaCha20Poly1305::generate_nonce(&mut AeadOsRng);
        let ciphertext = aead
            .encrypt(
                &nonce,
                chacha20poly1305::aead::Payload {
                    msg: &plaintext,
                    aad: self.session_id.as_bytes(),
                },
            )
            .unwrap();

        ClientFrame::Encrypted(EncryptedFrameDto {
            session_id: self.session_id.clone(),
            nonce: STANDARD.encode(nonce),
            ciphertext: STANDARD.encode(ciphertext),
        })
    }

    fn decrypt(&self, frame: ServerFrame) -> ServerFrame {
        let ServerFrame::Encrypted(frame) = frame else {
            panic!("expected encrypted server frame");
        };
        let aead = XChaCha20Poly1305::new_from_slice(&self.key).unwrap();
        let nonce = STANDARD.decode(frame.nonce).unwrap();
        let nonce = XNonce::from_slice(&nonce);
        let ciphertext = STANDARD.decode(frame.ciphertext).unwrap();
        let plaintext = aead
            .decrypt(
                nonce,
                chacha20poly1305::aead::Payload {
                    msg: &ciphertext,
                    aad: self.session_id.as_bytes(),
                },
            )
            .unwrap();

        serde_json::from_slice(&plaintext).unwrap()
    }

    async fn send(
        &self,
        server: &ChatServer,
        frame: ClientFrame,
        authenticated_account_id: Option<&str>,
    ) -> (ServerFrame, Option<String>) {
        let outcome = server
            .handle_frame(self.encrypt(&frame), authenticated_account_id)
            .await;
        let authenticated_account_id = outcome.authenticated_account_id;

        (self.decrypt(outcome.frame), authenticated_account_id)
    }
}

fn test_config() -> ServerConfig {
    ServerConfig {
        database: DatabaseConfig::InMemory,
        server_identity_seed: SERVER_IDENTITY_SEED,
        ..ServerConfig::default()
    }
}

async fn encrypted_register_and_login(
    server: &ChatServer,
    client: &TestEncryptedClient,
    account_id: &str,
    signing_key: &SigningKey,
) -> String {
    encrypted_register_and_login_as(server, client, account_id, signing_key, AccountType::User)
        .await
}

async fn encrypted_register_and_login_as(
    server: &ChatServer,
    client: &TestEncryptedClient,
    account_id: &str,
    signing_key: &SigningKey,
    account_type: AccountType,
) -> String {
    let verifying_key = VerifyingKey::from(signing_key);
    let (register, _) = client
        .send(
            server,
            ClientFrame::Register(RegisterRequest {
                account_id: account_id.to_string(),
                display_name: account_id.to_string(),
                public_key: STANDARD.encode(verifying_key.to_bytes()),
                account_type,
            }),
            None,
        )
        .await;

    assert!(matches!(register, ServerFrame::RegisterOk(_)));

    let (challenge, _) = client
        .send(
            server,
            ClientFrame::LoginBegin(LoginBeginRequest {
                account_id: account_id.to_string(),
            }),
            None,
        )
        .await;
    let ServerFrame::LoginChallenge(challenge) = challenge else {
        panic!("expected login challenge");
    };
    let challenge_bytes = STANDARD.decode(&challenge.challenge).unwrap();
    let signature = signing_key.sign(&challenge_bytes);
    let (login, authenticated_account_id) = client
        .send(
            server,
            ClientFrame::LoginFinish(LoginFinishRequest {
                challenge_id: challenge.challenge_id,
                signature: STANDARD.encode(signature.to_bytes()),
            }),
            None,
        )
        .await;

    assert!(matches!(login, ServerFrame::LoginOk(_)));

    authenticated_account_id.expect("login should authenticate connection")
}

#[tokio::test]
async fn encrypted_register_login_send_and_list_messages() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let signing_key = SigningKey::from_bytes(&[7_u8; 32]);
    let bot_key = SigningKey::from_bytes(&[8_u8; 32]);
    let account_id = encrypted_register_and_login(&server, &client, "alice", &signing_key).await;
    let bot_account_id =
        encrypted_register_and_login_as(&server, &client, "echo_bot", &bot_key, AccountType::Bot)
            .await;

    let (send, _) = client
        .send(
            &server,
            ClientFrame::SendMessage(SendMessageRequest {
                topic_id: "general".to_string(),
                target_bot_account_id: Some(bot_account_id.clone()),
                body: "hello from test".to_string(),
            }),
            Some(&account_id),
        )
        .await;

    assert!(matches!(send, ServerFrame::MessageCreated(_)));

    let (list, _) = client
        .send(
            &server,
            ClientFrame::ListMessages(ListMessagesRequest {
                topic_id: "general".to_string(),
                target_bot_account_id: Some(bot_account_id),
                limit: Some(10),
                before_message_id: None,
            }),
            Some(&account_id),
        )
        .await;
    let ServerFrame::MessagePage(page) = list else {
        panic!("expected message page");
    };

    assert_eq!(page.messages.len(), 1);
    assert_eq!(page.messages[0].body, "hello from test");
}

#[tokio::test]
async fn plaintext_register_is_rejected() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let signing_key = SigningKey::from_bytes(&[9_u8; 32]);
    let verifying_key = VerifyingKey::from(&signing_key);

    let response = server
        .handle_frame(
            ClientFrame::Register(RegisterRequest {
                account_id: "bob".to_string(),
                display_name: "Bob".to_string(),
                public_key: STANDARD.encode(verifying_key.to_bytes()),
                account_type: AccountType::User,
            }),
            None,
        )
        .await;

    let ServerFrame::Error(error) = response.frame else {
        panic!("expected plaintext registration error");
    };

    assert_eq!(error.code, "invalid_request");
    assert!(error.message.contains("encrypted transport required"));
}

#[tokio::test]
async fn encrypted_text_command_privmsg_and_history_work() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let signing_key = SigningKey::from_bytes(&[13_u8; 32]);
    let bot_key = SigningKey::from_bytes(&[23_u8; 32]);
    let account_id =
        encrypted_register_and_login(&server, &client, "command_user", &signing_key).await;
    let bot_account_id = encrypted_register_and_login_as(
        &server,
        &client,
        "command_bot",
        &bot_key,
        AccountType::Bot,
    )
    .await;

    let (privmsg, _) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::PrivMsg {
                topic: "#general".to_string(),
                target_bot_account_id: Some(bot_account_id.clone()),
                body: "hello using text command".to_string(),
            }),
            Some(&account_id),
        )
        .await;

    assert!(matches!(privmsg, ServerFrame::MessageCreated(_)));

    let (history, _) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::History {
                topic: "#general".to_string(),
                target_bot_account_id: Some(bot_account_id),
                limit: Some(10),
                before_message_id: None,
            }),
            Some(&account_id),
        )
        .await;
    let ServerFrame::MessagePage(page) = history else {
        panic!("expected text command history response");
    };

    assert_eq!(page.messages.len(), 1);
    assert_eq!(page.messages[0].body, "hello using text command");
}

#[tokio::test]
async fn encrypted_text_command_subscribe_bot_returns_subscription() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let signing_key = SigningKey::from_bytes(&[14_u8; 32]);
    let bot_key = SigningKey::from_bytes(&[24_u8; 32]);
    let account_id =
        encrypted_register_and_login(&server, &client, "subscriber", &signing_key).await;
    let bot_account_id = encrypted_register_and_login_as(
        &server,
        &client,
        "subscription_bot",
        &bot_key,
        AccountType::Bot,
    )
    .await;

    let outcome = server
        .handle_frame(
            client.encrypt(&ClientFrame::Command(TextCommand::SubscribeBot {
                bot_account_id: bot_account_id.clone(),
            })),
            Some(&account_id),
        )
        .await;

    assert_eq!(
        outcome.subscribed_bot_account_id.as_deref(),
        Some(bot_account_id.as_str())
    );
    assert!(outcome.encrypted_session_id.is_some());

    let ServerFrame::SubscribeBotOk(subscription) = client.decrypt(outcome.frame) else {
        panic!("expected subscribe bot ok");
    };

    assert_eq!(subscription.bot_account_id, bot_account_id);
}

#[tokio::test]
async fn encrypted_text_command_users_lists_registered_accounts() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let alice_key = SigningKey::from_bytes(&[21_u8; 32]);
    let bob_key = SigningKey::from_bytes(&[22_u8; 32]);
    let alice_account_id =
        encrypted_register_and_login(&server, &client, "alice_users", &alice_key).await;

    encrypted_register_and_login(&server, &client, "bob_users", &bob_key).await;

    let (users, _) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::Users { limit: Some(50) }),
            Some(&alice_account_id),
        )
        .await;
    let ServerFrame::UserList(users) = users else {
        panic!("expected user list");
    };
    let account_ids = users
        .users
        .iter()
        .map(|user| user.account_id.as_str())
        .collect::<Vec<_>>();

    assert!(account_ids.contains(&"alice_users"));
    assert!(account_ids.contains(&"bob_users"));
    assert!(account_ids.contains(&SERVER_CONTROL_BOT_ACCOUNT_ID));
}

#[tokio::test]
async fn user_messages_to_server_control_bot_get_responses() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let signing_key = SigningKey::from_bytes(&[25_u8; 32]);
    let account_id =
        encrypted_register_and_login(&server, &client, "server_control_user", &signing_key).await;

    let (send, _) = client
        .send(
            &server,
            ClientFrame::SendMessage(SendMessageRequest {
                topic_id: "control".to_string(),
                target_bot_account_id: Some(SERVER_CONTROL_BOT_ACCOUNT_ID.to_string()),
                body: "!ping".to_string(),
            }),
            Some(&account_id),
        )
        .await;

    assert!(matches!(send, ServerFrame::MessageCreated(_)));

    let (list, _) = client
        .send(
            &server,
            ClientFrame::ListMessages(ListMessagesRequest {
                topic_id: "control".to_string(),
                target_bot_account_id: Some(SERVER_CONTROL_BOT_ACCOUNT_ID.to_string()),
                limit: Some(10),
                before_message_id: None,
            }),
            Some(&account_id),
        )
        .await;
    let ServerFrame::MessagePage(page) = list else {
        panic!("expected server control message page");
    };
    let bodies = page
        .messages
        .iter()
        .map(|message| message.body.as_str())
        .collect::<Vec<_>>();

    assert!(bodies.contains(&"!ping"));
    assert!(bodies.contains(&"pong"));
    assert!(page.messages.iter().any(|message| {
        message.sender_account_id == SERVER_CONTROL_BOT_ACCOUNT_ID && message.body == "pong"
    }));
}

#[tokio::test]
async fn server_reports_control_topic_for_server_bot() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let signing_key = SigningKey::from_bytes(&[29_u8; 32]);
    let account_id =
        encrypted_register_and_login(&server, &client, "topic_user", &signing_key).await;

    let (topics, _) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::Topics {
                target_bot_account_id: SERVER_CONTROL_BOT_ACCOUNT_ID.to_string(),
            }),
            Some(&account_id),
        )
        .await;
    let ServerFrame::TopicList(topics) = topics else {
        panic!("expected topic list");
    };

    assert_eq!(topics.topics.len(), 1);
    assert_eq!(topics.topics[0].id, "control");
    assert_eq!(topics.topics[0].kind, "control");
}

#[tokio::test]
async fn server_control_bot_can_create_bot_account() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let signing_key = SigningKey::from_bytes(&[27_u8; 32]);
    let bot_key = SigningKey::from_bytes(&[28_u8; 32]);
    let bot_public_key = VerifyingKey::from(&bot_key).to_bytes();
    let account_id =
        encrypted_register_and_login(&server, &client, "server_admin", &signing_key).await;
    let create_command = format!(
        "!create-bot external_bot {} External Bot",
        STANDARD.encode(bot_public_key)
    );

    let (send, _) = client
        .send(
            &server,
            ClientFrame::SendMessage(SendMessageRequest {
                topic_id: "control".to_string(),
                target_bot_account_id: Some(SERVER_CONTROL_BOT_ACCOUNT_ID.to_string()),
                body: create_command,
            }),
            Some(&account_id),
        )
        .await;

    assert!(matches!(send, ServerFrame::MessageCreated(_)));

    let (list, _) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::Users { limit: Some(100) }),
            Some(&account_id),
        )
        .await;
    let ServerFrame::UserList(users) = list else {
        panic!("expected user list");
    };
    let created_bot = users
        .users
        .iter()
        .find(|user| user.account_id == "external_bot")
        .expect("server control command should create bot account");

    assert_eq!(created_bot.display_name, "External Bot");
    assert_eq!(created_bot.account_type, AccountType::Bot);

    let server_identity = SigningKey::from_bytes(&SERVER_IDENTITY_SEED);
    let server_public_key = VerifyingKey::from(&server_identity).to_bytes();
    let (challenge, _) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::Connect {
                account_id: Some("external_bot".to_string()),
                display_name: Some("External Bot".to_string()),
                public_key: STANDARD.encode(bot_public_key),
                account_type: AccountType::Bot,
            }),
            None,
        )
        .await;
    let ServerFrame::ConnectChallenge(challenge) = challenge else {
        panic!("expected connect challenge");
    };

    assert!(challenge.account_exists);

    let challenge_bytes = STANDARD.decode(&challenge.challenge).unwrap();
    let signed_message = connect_signature_message(
        &server_public_key,
        &bot_public_key,
        &challenge.account_id,
        &challenge_bytes,
    );
    let signature = bot_key.sign(&signed_message);
    let (connected, authenticated_account_id) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::ConnectProof {
                challenge_id: challenge.challenge_id,
                signature: STANDARD.encode(signature.to_bytes()),
            }),
            None,
        )
        .await;
    let ServerFrame::ConnectOk(connected) = connected else {
        panic!("expected connect ok");
    };

    assert_eq!(connected.account_id, "external_bot");
    assert_eq!(connected.account_type, AccountType::Bot);
    assert!(!connected.created);
    assert_eq!(authenticated_account_id.as_deref(), Some("external_bot"));
}

#[tokio::test]
async fn bot_accounts_cannot_subscribe() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let bot_key = SigningKey::from_bytes(&[26_u8; 32]);
    let bot_account_id = encrypted_register_and_login_as(
        &server,
        &client,
        "subscribing_bot",
        &bot_key,
        AccountType::Bot,
    )
    .await;

    let (subscribe, _) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::SubscribeBot {
                bot_account_id: bot_account_id.clone(),
            }),
            Some(&bot_account_id),
        )
        .await;

    let ServerFrame::Error(error) = subscribe else {
        panic!("expected bot subscription error");
    };

    assert_eq!(error.code, "invalid_request");
    assert!(error.message.contains("only user accounts can subscribe"));
}

#[tokio::test]
async fn encrypted_text_command_connect_creates_then_logs_in_existing_account() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let signing_key = SigningKey::from_bytes(&[19_u8; 32]);
    let verifying_key = VerifyingKey::from(&signing_key);
    let server_identity = SigningKey::from_bytes(&SERVER_IDENTITY_SEED);
    let server_public_key = VerifyingKey::from(&server_identity).to_bytes();

    for expected_created in [true, false] {
        let (challenge, _) = client
            .send(
                &server,
                ClientFrame::Command(TextCommand::Connect {
                    account_id: Some("connect_user".to_string()),
                    display_name: Some("Connect User".to_string()),
                    public_key: STANDARD.encode(verifying_key.to_bytes()),
                    account_type: AccountType::User,
                }),
                None,
            )
            .await;
        let ServerFrame::ConnectChallenge(challenge) = challenge else {
            panic!("expected connect challenge");
        };

        assert_eq!(challenge.account_id, "connect_user");
        assert_eq!(challenge.account_exists, !expected_created);

        let challenge_bytes = STANDARD.decode(&challenge.challenge).unwrap();
        let signed_message = connect_signature_message(
            &server_public_key,
            &verifying_key.to_bytes(),
            &challenge.account_id,
            &challenge_bytes,
        );
        let signature = signing_key.sign(&signed_message);
        let (connected, authenticated_account_id) = client
            .send(
                &server,
                ClientFrame::Command(TextCommand::ConnectProof {
                    challenge_id: challenge.challenge_id,
                    signature: STANDARD.encode(signature.to_bytes()),
                }),
                None,
            )
            .await;
        let ServerFrame::ConnectOk(connected) = connected else {
            panic!("expected connect ok");
        };

        assert_eq!(connected.account_id, "connect_user");
        assert_eq!(connected.created, expected_created);
        assert_eq!(authenticated_account_id.as_deref(), Some("connect_user"));
    }

    let different_key = SigningKey::from_bytes(&[20_u8; 32]);
    let (mismatched, _) = client
        .send(
            &server,
            ClientFrame::Command(TextCommand::Connect {
                account_id: Some("connect_user".to_string()),
                display_name: Some("Connect User".to_string()),
                public_key: STANDARD.encode(VerifyingKey::from(&different_key).to_bytes()),
                account_type: AccountType::User,
            }),
            None,
        )
        .await;

    assert!(matches!(mismatched, ServerFrame::Error(_)));
}

#[tokio::test]
async fn encrypted_business_errors_stay_inside_encrypted_transport() {
    let server = ChatServer::new(test_config()).await.unwrap();
    let client = TestEncryptedClient::connect(&server).await;
    let signing_key = SigningKey::from_bytes(&[17_u8; 32]);
    let verifying_key = VerifyingKey::from(&signing_key);
    let register_request = RegisterRequest {
        account_id: "duplicate".to_string(),
        display_name: "Duplicate".to_string(),
        public_key: STANDARD.encode(verifying_key.to_bytes()),
        account_type: AccountType::User,
    };
    let (first, _) = client
        .send(
            &server,
            ClientFrame::Register(register_request.clone()),
            None,
        )
        .await;

    assert!(matches!(first, ServerFrame::RegisterOk(_)));

    let (second, _) = client
        .send(&server, ClientFrame::Register(register_request), None)
        .await;
    let ServerFrame::Error(error) = second else {
        panic!("expected encrypted business error");
    };

    assert_eq!(error.code, "account_already_exists");
}

#[tokio::test]
async fn sqlite_file_persists_accounts_and_messages_across_restart() {
    let database_path =
        std::env::temp_dir().join(format!("botchat-server-{}.sqlite3", Uuid::new_v4()));
    let signing_key = SigningKey::from_bytes(&[11_u8; 32]);
    let bot_key = SigningKey::from_bytes(&[12_u8; 32]);

    {
        let server = ChatServer::new(ServerConfig {
            database: DatabaseConfig::Path(database_path.clone()),
            server_identity_seed: SERVER_IDENTITY_SEED,
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        let client = TestEncryptedClient::connect(&server).await;
        let account_id =
            encrypted_register_and_login(&server, &client, "persisted", &signing_key).await;
        let bot_account_id = encrypted_register_and_login_as(
            &server,
            &client,
            "persisted_bot",
            &bot_key,
            AccountType::Bot,
        )
        .await;

        let (send, _) = client
            .send(
                &server,
                ClientFrame::SendMessage(SendMessageRequest {
                    topic_id: "persisted-room".to_string(),
                    target_bot_account_id: Some(bot_account_id),
                    body: "message survives restart".to_string(),
                }),
                Some(&account_id),
            )
            .await;

        assert!(matches!(send, ServerFrame::MessageCreated(_)));
    }

    {
        let restarted = ChatServer::new(ServerConfig {
            database: DatabaseConfig::Path(database_path.clone()),
            server_identity_seed: SERVER_IDENTITY_SEED,
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        let client = TestEncryptedClient::connect(&restarted).await;
        let (challenge, _) = client
            .send(
                &restarted,
                ClientFrame::LoginBegin(LoginBeginRequest {
                    account_id: "persisted".to_string(),
                }),
                None,
            )
            .await;
        let ServerFrame::LoginChallenge(challenge) = challenge else {
            panic!("expected login challenge after restart");
        };
        let challenge_bytes = STANDARD.decode(&challenge.challenge).unwrap();
        let signature = signing_key.sign(&challenge_bytes);
        let (login, authenticated_account_id) = client
            .send(
                &restarted,
                ClientFrame::LoginFinish(LoginFinishRequest {
                    challenge_id: challenge.challenge_id,
                    signature: STANDARD.encode(signature.to_bytes()),
                }),
                None,
            )
            .await;

        assert!(matches!(login, ServerFrame::LoginOk(_)));

        let account_id = authenticated_account_id.unwrap();
        let (list, _) = client
            .send(
                &restarted,
                ClientFrame::ListMessages(ListMessagesRequest {
                    topic_id: "persisted-room".to_string(),
                    target_bot_account_id: Some("persisted_bot".to_string()),
                    limit: Some(10),
                    before_message_id: None,
                }),
                Some(&account_id),
            )
            .await;
        let ServerFrame::MessagePage(page) = list else {
            panic!("expected persisted message page");
        };

        assert_eq!(page.messages.len(), 1);
        assert_eq!(page.messages[0].body, "message survives restart");
    }

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn message_ids_are_uuids() {
    let database = SqliteDatabase::in_memory().await.unwrap();
    let messages = MessageService::new(MessageStore::new(database));
    let created = messages
        .send(
            "alice".to_string(),
            SendMessageRequest {
                topic_id: "general".to_string(),
                target_bot_account_id: None,
                body: "uuid please".to_string(),
            },
        )
        .await
        .unwrap();

    Uuid::parse_str(&created.id).expect("message id should be a UUID");
}

#[tokio::test]
async fn message_pagination_uses_before_message_id() {
    let database = SqliteDatabase::in_memory().await.unwrap();
    let messages = MessageService::new(MessageStore::new(database));

    for index in 0..15 {
        messages
            .send(
                "alice".to_string(),
                SendMessageRequest {
                    topic_id: "general".to_string(),
                    target_bot_account_id: None,
                    body: format!("message-{index}"),
                },
            )
            .await
            .unwrap();
    }

    let latest = messages
        .list(ListMessagesRequest {
            topic_id: "general".to_string(),
            target_bot_account_id: None,
            limit: Some(5),
            before_message_id: None,
        })
        .await
        .unwrap();

    assert_eq!(latest.messages[0].body, "message-10");
    assert_eq!(latest.messages[4].body, "message-14");
    assert!(latest.has_more);

    let older = messages
        .list(ListMessagesRequest {
            topic_id: "general".to_string(),
            target_bot_account_id: None,
            limit: Some(5),
            before_message_id: Some(latest.messages[0].id.clone()),
        })
        .await
        .unwrap();

    assert_eq!(older.messages[0].body, "message-5");
    assert_eq!(older.messages[4].body, "message-9");
    assert!(older.has_more);
}

#[tokio::test]
async fn crypto_session_encrypts_and_decrypts_payloads() {
    let crypto = CryptoService::default();
    let client_secret = EphemeralSecret::random_from_rng(OsRng);
    let client_public = PublicKey::from(&client_secret);
    let handshake = crypto
        .handshake(CryptoHandshakeRequest {
            client_ephemeral_public_key: STANDARD.encode(client_public.as_bytes()),
        })
        .await
        .unwrap();
    let encrypted = crypto
        .encrypt(
            &handshake.session_id,
            b"{\"type\":\"ping\"}",
            handshake.session_id.as_bytes(),
        )
        .await
        .unwrap();
    let decrypted = crypto
        .decrypt(
            &EncryptedFrameDto {
                session_id: handshake.session_id,
                nonce: encrypted.nonce,
                ciphertext: encrypted.ciphertext,
            },
            encrypted.session_id.as_bytes(),
        )
        .await
        .unwrap();

    assert_eq!(decrypted, b"{\"type\":\"ping\"}");
}
