use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng as AeadOsRng};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand_core::{OsRng, RngCore};
use tokio::io::BufReader;
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use x25519_dalek::{EphemeralSecret, PublicKey};

use crate::crypto::handshake::{
    connect_signature_message, derive_transport_key, handshake_signature_message,
};
use crate::crypto::identity::{
    account_id_from_identity_seed, normalize_public_key, parse_public_key,
};
use crate::error::{Result, SdkError};
use crate::protocol::command::TextCommand;
use crate::protocol::dto::{
    AccountType, ConnectChallengeDto, CryptoHandshakeRequest, EncryptedFrameDto, MessageDto,
    MessagePageDto, SubscribeBotOkDto, TopicListDto, UserListDto,
};
use crate::protocol::{ClientFrame, ServerFrame};
use crate::transport::frame::{read_server_frame, write_client_frame};

pub type IdentitySeed = [u8; 32];
pub type ServerPublicKey = [u8; 32];

#[derive(Debug, Clone)]
pub struct ConnectConfig {
    pub server_addr: String,
    pub server_public_key: String,
    pub identity_seed: IdentitySeed,
    pub account_id: Option<String>,
    pub display_name: Option<String>,
    pub account_type: AccountType,
}

pub struct ChatClient {
    server_addr: String,
    account_id: String,
    signing_key: SigningKey,
    session_id: String,
    key: [u8; 32],
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

impl ChatClient {
    pub fn generate_identity_seed() -> IdentitySeed {
        let mut seed = [0_u8; 32];

        OsRng.fill_bytes(&mut seed);

        seed
    }

    pub fn account_id_from_identity_seed(identity_seed: IdentitySeed) -> String {
        account_id_from_identity_seed(identity_seed)
    }

    pub fn normalize_server_public_key(value: String) -> Result<String> {
        normalize_public_key(&value)
    }

    pub async fn connect(config: ConnectConfig) -> Result<Self> {
        let server_addr = validate_non_empty("server address", config.server_addr)?;
        let trusted_server_key = parse_public_key(&config.server_public_key)?;
        let requested_account_id = normalize_optional_account_id(config.account_id);
        let signing_key = SigningKey::from_bytes(&config.identity_seed);
        let public_key = STANDARD.encode(VerifyingKey::from(&signing_key).to_bytes());
        let mut client = Self::open_transport(
            server_addr,
            requested_account_id.clone().unwrap_or_default(),
            signing_key,
            trusted_server_key,
        )
        .await?;
        let challenge = client
            .send_text_command(TextCommand::Connect {
                account_id: requested_account_id,
                public_key,
                display_name: normalize_optional_display_name(config.display_name),
                account_type: config.account_type,
            })
            .await?
            .expect_connect_challenge()?;

        client.finish_connect(challenge, trusted_server_key).await?;

        Ok(client)
    }

    pub fn server_addr(&self) -> &str {
        &self.server_addr
    }

    pub fn account_id(&self) -> &str {
        &self.account_id
    }

    pub async fn send_message(&mut self, topic_id: &str, body: &str) -> Result<MessageDto> {
        self.send_message_to_bot(topic_id, body, None).await
    }

    pub async fn send_message_to_bot(
        &mut self,
        topic_id: &str,
        body: &str,
        target_bot_account_id: Option<&str>,
    ) -> Result<MessageDto> {
        let frame = self
            .send_text_command(TextCommand::PrivMsg {
                topic: topic_id.to_string(),
                target_bot_account_id: target_bot_account_id.map(str::to_string),
                body: body.to_string(),
            })
            .await?;

        frame.expect_message_created()
    }

    pub async fn list_messages(
        &mut self,
        topic_id: &str,
        limit: usize,
        before_message_id: Option<String>,
    ) -> Result<MessagePageDto> {
        self.list_messages_for_bot(topic_id, None, limit, before_message_id)
            .await
    }

    pub async fn list_messages_for_bot(
        &mut self,
        topic_id: &str,
        target_bot_account_id: Option<&str>,
        limit: usize,
        before_message_id: Option<String>,
    ) -> Result<MessagePageDto> {
        let frame = self
            .send_text_command(TextCommand::History {
                topic: topic_id.to_string(),
                target_bot_account_id: target_bot_account_id.map(str::to_string),
                limit: Some(limit),
                before_message_id,
            })
            .await?;

        frame.expect_message_page()
    }

    pub async fn list_topics_for_bot(
        &mut self,
        target_bot_account_id: &str,
    ) -> Result<TopicListDto> {
        let frame = self
            .send_text_command(TextCommand::Topics {
                target_bot_account_id: target_bot_account_id.to_string(),
            })
            .await?;

        frame.expect_topic_list()
    }

    pub async fn list_users(&mut self, limit: Option<usize>) -> Result<UserListDto> {
        let frame = self.send_text_command(TextCommand::Users { limit }).await?;

        frame.expect_user_list()
    }

    pub async fn subscribe_bot(&mut self, bot_account_id: &str) -> Result<SubscribeBotOkDto> {
        let frame = self
            .send_text_command(TextCommand::SubscribeBot {
                bot_account_id: bot_account_id.to_string(),
            })
            .await?;

        frame.expect_subscribe_bot_ok()
    }

    pub async fn next_server_frame(&mut self) -> Result<Option<ServerFrame>> {
        match read_server_frame(&mut self.reader).await? {
            Some(ServerFrame::Encrypted(frame)) => {
                let frame = self.decrypt_server_frame(frame)?;

                match frame {
                    ServerFrame::Error(error) => Err(SdkError::remote(error.code, error.message)),
                    frame => Ok(Some(frame)),
                }
            }
            Some(ServerFrame::Error(error)) => Err(SdkError::remote(error.code, error.message)),
            Some(frame) => Ok(Some(frame)),
            None => Ok(None),
        }
    }

    pub async fn next_message(&mut self) -> Result<Option<MessageDto>> {
        while let Some(frame) = self.next_server_frame().await? {
            if let ServerFrame::MessageCreated(message) = frame {
                return Ok(Some(message));
            }
        }

        Ok(None)
    }

    pub async fn send_text_command(&mut self, command: TextCommand) -> Result<ServerFrame> {
        self.send_encrypted(ClientFrame::Command(command)).await
    }

    async fn open_transport(
        server_addr: String,
        account_id: String,
        signing_key: SigningKey,
        trusted_server_key: ServerPublicKey,
    ) -> Result<Self> {
        let stream = TcpStream::connect(server_addr.as_str()).await?;
        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);
        let (session_id, key) =
            perform_handshake(&mut reader, &mut writer, trusted_server_key).await?;

        Ok(Self {
            server_addr,
            account_id,
            signing_key,
            session_id,
            key,
            reader,
            writer,
        })
    }

    async fn finish_connect(
        &mut self,
        challenge: ConnectChallengeDto,
        trusted_server_key: ServerPublicKey,
    ) -> Result<()> {
        let challenge_account_id = challenge.account_id.clone();
        let challenge_bytes = STANDARD
            .decode(&challenge.challenge)
            .map_err(|_| SdkError::InvalidRequest("invalid connect challenge".to_string()))?;
        let client_public_key = VerifyingKey::from(&self.signing_key).to_bytes();
        let signature_message = connect_signature_message(
            &trusted_server_key,
            &client_public_key,
            &challenge.account_id,
            &challenge_bytes,
        );
        let signature = self.signing_key.sign(&signature_message);
        let connect_ok = self
            .send_text_command(TextCommand::ConnectProof {
                challenge_id: challenge.challenge_id,
                signature: STANDARD.encode(signature.to_bytes()),
            })
            .await?
            .expect_connect_ok()?;

        if connect_ok.account_id != challenge_account_id {
            return Err(SdkError::InvalidRequest(
                "server changed account id during connect".to_string(),
            ));
        }

        self.account_id = connect_ok.account_id;

        Ok(())
    }

    async fn send_encrypted(&mut self, frame: ClientFrame) -> Result<ServerFrame> {
        let plaintext = serde_json::to_vec(&frame)?;
        let encrypted = self.encrypt_payload(&plaintext)?;

        write_client_frame(&mut self.writer, &ClientFrame::Encrypted(encrypted)).await?;

        match read_server_frame(&mut self.reader).await? {
            Some(ServerFrame::Encrypted(frame)) => self.decrypt_server_frame(frame),
            Some(ServerFrame::Error(error)) => Err(SdkError::remote(error.code, error.message)),
            Some(frame) => Err(SdkError::InvalidRequest(format!(
                "expected encrypted server response, got {}",
                server_frame_kind(&frame)
            ))),
            None => Err(SdkError::InvalidRequest(
                "server closed the connection".to_string(),
            )),
        }
    }

    fn encrypt_payload(&self, plaintext: &[u8]) -> Result<EncryptedFrameDto> {
        let aead = XChaCha20Poly1305::new_from_slice(&self.key)
            .map_err(|_| SdkError::InvalidCryptoSession)?;
        let nonce = XChaCha20Poly1305::generate_nonce(&mut AeadOsRng);
        let ciphertext = aead
            .encrypt(
                &nonce,
                chacha20poly1305::aead::Payload {
                    msg: plaintext,
                    aad: self.session_id.as_bytes(),
                },
            )
            .map_err(|_| SdkError::InvalidEncryptedPayload)?;

        Ok(EncryptedFrameDto {
            session_id: self.session_id.clone(),
            nonce: STANDARD.encode(nonce),
            ciphertext: STANDARD.encode(ciphertext),
        })
    }

    fn decrypt_server_frame(&self, frame: EncryptedFrameDto) -> Result<ServerFrame> {
        if frame.session_id != self.session_id {
            return Err(SdkError::InvalidCryptoSession);
        }

        let aead = XChaCha20Poly1305::new_from_slice(&self.key)
            .map_err(|_| SdkError::InvalidCryptoSession)?;
        let nonce = decode_base64_array::<24>(&frame.nonce, "nonce")?;
        let ciphertext = STANDARD
            .decode(&frame.ciphertext)
            .map_err(|_| SdkError::InvalidEncryptedPayload)?;
        let plaintext = aead
            .decrypt(
                XNonce::from_slice(&nonce),
                chacha20poly1305::aead::Payload {
                    msg: &ciphertext,
                    aad: self.session_id.as_bytes(),
                },
            )
            .map_err(|_| SdkError::InvalidEncryptedPayload)?;

        Ok(serde_json::from_slice(&plaintext)?)
    }
}

async fn perform_handshake(
    reader: &mut BufReader<OwnedReadHalf>,
    writer: &mut OwnedWriteHalf,
    trusted_server_key: ServerPublicKey,
) -> Result<(String, [u8; 32])> {
    let client_secret = EphemeralSecret::random_from_rng(OsRng);
    let client_public = PublicKey::from(&client_secret);

    write_client_frame(
        writer,
        &ClientFrame::CryptoHandshake(CryptoHandshakeRequest {
            client_ephemeral_public_key: STANDARD.encode(client_public.as_bytes()),
        }),
    )
    .await?;

    let Some(ServerFrame::CryptoHandshakeOk(handshake)) = read_server_frame(reader).await? else {
        return Err(SdkError::InvalidRequest(
            "server did not complete crypto handshake".to_string(),
        ));
    };
    let server_identity_public_key =
        decode_base64_array::<32>(&handshake.server_identity_public_key, "server identity key")?;

    if server_identity_public_key != trusted_server_key {
        return Err(SdkError::InvalidRequest(
            "server identity did not match configured public key".to_string(),
        ));
    }

    let server_ephemeral_public_key = decode_base64_array::<32>(
        &handshake.server_ephemeral_public_key,
        "server ephemeral key",
    )?;
    let server_public = PublicKey::from(server_ephemeral_public_key);
    let signature_bytes = decode_base64_array::<64>(&handshake.server_signature, "signature")?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| SdkError::InvalidSignature)?;
    let signature_message = handshake_signature_message(
        &handshake.session_id,
        client_public.as_bytes(),
        server_public.as_bytes(),
    );
    let trusted_server_key =
        VerifyingKey::from_bytes(&trusted_server_key).map_err(|_| SdkError::InvalidPublicKey)?;

    trusted_server_key
        .verify(&signature_message, &signature)
        .map_err(|_| SdkError::InvalidSignature)?;

    let shared_secret = client_secret.diffie_hellman(&server_public);
    let key = derive_transport_key(shared_secret.as_bytes())?;

    Ok((handshake.session_id, key))
}

fn validate_non_empty(name: &str, value: String) -> Result<String> {
    let trimmed = value.trim();

    if trimmed.is_empty() {
        Err(SdkError::InvalidRequest(format!("{name} cannot be empty")))
    } else {
        Ok(trimmed.to_string())
    }
}

fn normalize_optional_account_id(account_id: Option<String>) -> Option<String> {
    account_id
        .as_deref()
        .map(str::trim)
        .filter(|account_id| !account_id.is_empty())
        .map(str::to_string)
}

fn normalize_optional_display_name(display_name: Option<String>) -> Option<String> {
    display_name
        .as_deref()
        .map(str::trim)
        .filter(|display_name| !display_name.is_empty())
        .map(str::to_string)
}

fn decode_base64_array<const N: usize>(value: &str, label: &str) -> Result<[u8; N]> {
    STANDARD
        .decode(value.trim())
        .map_err(|_| SdkError::InvalidRequest(format!("invalid base64 {label}")))?
        .try_into()
        .map_err(|_| SdkError::InvalidRequest(format!("invalid {label} length")))
}

fn server_frame_kind(frame: &ServerFrame) -> &'static str {
    match frame {
        ServerFrame::CryptoHandshakeOk(_) => "crypto_handshake_ok",
        ServerFrame::RegisterOk(_) => "register_ok",
        ServerFrame::ConnectChallenge(_) => "connect_challenge",
        ServerFrame::ConnectOk(_) => "connect_ok",
        ServerFrame::LoginChallenge(_) => "login_challenge",
        ServerFrame::LoginOk(_) => "login_ok",
        ServerFrame::MessageCreated(_) => "message_created",
        ServerFrame::MessagePage(_) => "message_page",
        ServerFrame::TopicList(_) => "topic_list",
        ServerFrame::SubscribeBotOk(_) => "subscribe_bot_ok",
        ServerFrame::UserList(_) => "user_list",
        ServerFrame::Encrypted(_) => "encrypted",
        ServerFrame::Error(_) => "error",
        ServerFrame::Pong => "pong",
    }
}

trait ServerFrameExt {
    fn expect_connect_challenge(self) -> Result<ConnectChallengeDto>;
    fn expect_connect_ok(self) -> Result<crate::protocol::dto::ConnectOkDto>;
    fn expect_message_created(self) -> Result<MessageDto>;
    fn expect_message_page(self) -> Result<MessagePageDto>;
    fn expect_topic_list(self) -> Result<TopicListDto>;
    fn expect_subscribe_bot_ok(self) -> Result<SubscribeBotOkDto>;
    fn expect_user_list(self) -> Result<UserListDto>;
}

impl ServerFrameExt for ServerFrame {
    fn expect_connect_challenge(self) -> Result<ConnectChallengeDto> {
        match self {
            ServerFrame::ConnectChallenge(challenge) => Ok(challenge),
            ServerFrame::Error(error) => Err(SdkError::remote(error.code, error.message)),
            frame => Err(SdkError::InvalidRequest(format!(
                "expected connect_challenge, got {}",
                server_frame_kind(&frame)
            ))),
        }
    }

    fn expect_connect_ok(self) -> Result<crate::protocol::dto::ConnectOkDto> {
        match self {
            ServerFrame::ConnectOk(connect) => Ok(connect),
            ServerFrame::Error(error) => Err(SdkError::remote(error.code, error.message)),
            frame => Err(SdkError::InvalidRequest(format!(
                "expected connect_ok, got {}",
                server_frame_kind(&frame)
            ))),
        }
    }

    fn expect_message_created(self) -> Result<MessageDto> {
        match self {
            ServerFrame::MessageCreated(message) => Ok(message),
            ServerFrame::Error(error) => Err(SdkError::remote(error.code, error.message)),
            frame => Err(SdkError::InvalidRequest(format!(
                "expected message_created, got {}",
                server_frame_kind(&frame)
            ))),
        }
    }

    fn expect_message_page(self) -> Result<MessagePageDto> {
        match self {
            ServerFrame::MessagePage(page) => Ok(page),
            ServerFrame::Error(error) => Err(SdkError::remote(error.code, error.message)),
            frame => Err(SdkError::InvalidRequest(format!(
                "expected message_page, got {}",
                server_frame_kind(&frame)
            ))),
        }
    }

    fn expect_topic_list(self) -> Result<TopicListDto> {
        match self {
            ServerFrame::TopicList(topics) => Ok(topics),
            ServerFrame::Error(error) => Err(SdkError::remote(error.code, error.message)),
            frame => Err(SdkError::InvalidRequest(format!(
                "expected topic_list, got {}",
                server_frame_kind(&frame)
            ))),
        }
    }

    fn expect_subscribe_bot_ok(self) -> Result<SubscribeBotOkDto> {
        match self {
            ServerFrame::SubscribeBotOk(subscription) => Ok(subscription),
            ServerFrame::Error(error) => Err(SdkError::remote(error.code, error.message)),
            frame => Err(SdkError::InvalidRequest(format!(
                "expected subscribe_bot_ok, got {}",
                server_frame_kind(&frame)
            ))),
        }
    }

    fn expect_user_list(self) -> Result<UserListDto> {
        match self {
            ServerFrame::UserList(users) => Ok(users),
            ServerFrame::Error(error) => Err(SdkError::remote(error.code, error.message)),
            frame => Err(SdkError::InvalidRequest(format!(
                "expected user_list, got {}",
                server_frame_kind(&frame)
            ))),
        }
    }
}
