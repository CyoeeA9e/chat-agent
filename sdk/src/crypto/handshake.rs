use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng as AeadOsRng};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use sha2::Sha256;
use tokio::sync::RwLock;
use uuid::Uuid;
use x25519_dalek::{EphemeralSecret, PublicKey};

use crate::crypto::identity::ServerIdentity;
use crate::error::{Result, SdkError};
use crate::protocol::dto::{CryptoHandshakeDto, CryptoHandshakeRequest, EncryptedFrameDto};

const TRANSPORT_SALT: &[u8] = b"botchat-transport-v1";
const TRANSPORT_INFO: &[u8] = b"client-server-aead";
const HANDSHAKE_DOMAIN: &[u8] = b"botchat-server-handshake-v1";
const CONNECT_SIGNATURE_DOMAIN: &[u8] = b"botchat-connect-v1";

#[derive(Debug, Clone)]
struct SessionCipher {
    key: [u8; 32],
}

#[derive(Debug, Clone)]
pub struct CryptoService {
    sessions: Arc<RwLock<HashMap<String, SessionCipher>>>,
    identity: ServerIdentity,
}

impl CryptoService {
    pub fn new(identity: ServerIdentity) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            identity,
        }
    }

    pub async fn handshake(&self, request: CryptoHandshakeRequest) -> Result<CryptoHandshakeDto> {
        let client_public = decode_x25519_public_key(&request.client_ephemeral_public_key)?;
        let server_secret = EphemeralSecret::random_from_rng(AeadOsRng);
        let server_public = PublicKey::from(&server_secret);
        let shared_secret = server_secret.diffie_hellman(&client_public);
        let key = derive_transport_key(shared_secret.as_bytes())?;
        let session_id = Uuid::new_v4().to_string();
        let signature_message = handshake_signature_message(
            &session_id,
            client_public.as_bytes(),
            server_public.as_bytes(),
        );
        let signature = self.identity.sign(&signature_message);

        self.sessions
            .write()
            .await
            .insert(session_id.clone(), SessionCipher { key });

        Ok(CryptoHandshakeDto {
            session_id,
            server_identity_public_key: self.identity.public_key_base64(),
            server_ephemeral_public_key: STANDARD.encode(server_public.as_bytes()),
            server_signature: STANDARD.encode(signature),
        })
    }

    pub async fn encrypt(
        &self,
        session_id: &str,
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<EncryptedFrameDto> {
        let cipher = self.session_cipher(session_id).await?;
        let aead = XChaCha20Poly1305::new_from_slice(&cipher.key)
            .map_err(|_| SdkError::InvalidCryptoSession)?;
        let nonce = XChaCha20Poly1305::generate_nonce(&mut AeadOsRng);
        let ciphertext = aead
            .encrypt(
                &nonce,
                chacha20poly1305::aead::Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| SdkError::InvalidEncryptedPayload)?;

        Ok(EncryptedFrameDto {
            session_id: session_id.to_string(),
            nonce: STANDARD.encode(nonce),
            ciphertext: STANDARD.encode(ciphertext),
        })
    }

    pub async fn decrypt(&self, frame: &EncryptedFrameDto, aad: &[u8]) -> Result<Vec<u8>> {
        let cipher = self.session_cipher(&frame.session_id).await?;
        let aead = XChaCha20Poly1305::new_from_slice(&cipher.key)
            .map_err(|_| SdkError::InvalidCryptoSession)?;
        let nonce = STANDARD
            .decode(&frame.nonce)
            .map_err(|_| SdkError::InvalidEncryptedPayload)?;

        if nonce.len() != 24 {
            return Err(SdkError::InvalidEncryptedPayload);
        }

        let nonce = XNonce::from_slice(&nonce);
        let ciphertext = STANDARD
            .decode(&frame.ciphertext)
            .map_err(|_| SdkError::InvalidEncryptedPayload)?;

        aead.decrypt(
            nonce,
            chacha20poly1305::aead::Payload {
                msg: &ciphertext,
                aad,
            },
        )
        .map_err(|_| SdkError::InvalidEncryptedPayload)
    }

    async fn session_cipher(&self, session_id: &str) -> Result<SessionCipher> {
        self.sessions
            .read()
            .await
            .get(session_id)
            .cloned()
            .ok_or(SdkError::InvalidCryptoSession)
    }
}

fn decode_x25519_public_key(public_key: &str) -> Result<PublicKey> {
    let bytes = STANDARD
        .decode(public_key)
        .map_err(|_| SdkError::InvalidPublicKey)?;
    let bytes: [u8; 32] = bytes.try_into().map_err(|_| SdkError::InvalidPublicKey)?;

    Ok(PublicKey::from(bytes))
}

pub fn derive_transport_key(shared_secret: &[u8; 32]) -> Result<[u8; 32]> {
    let hkdf = Hkdf::<Sha256>::new(Some(TRANSPORT_SALT), shared_secret);
    let mut key = [0_u8; 32];

    hkdf.expand(TRANSPORT_INFO, &mut key)
        .map_err(|_| SdkError::InvalidCryptoSession)?;

    Ok(key)
}

pub fn handshake_signature_message(
    session_id: &str,
    client_ephemeral_public_key: &[u8; 32],
    server_ephemeral_public_key: &[u8; 32],
) -> Vec<u8> {
    let mut message = Vec::with_capacity(32 + session_id.len() + 64);

    message.extend_from_slice(HANDSHAKE_DOMAIN);
    message.extend_from_slice(&(session_id.len() as u32).to_be_bytes());
    message.extend_from_slice(session_id.as_bytes());
    message.extend_from_slice(client_ephemeral_public_key);
    message.extend_from_slice(server_ephemeral_public_key);

    message
}

pub fn connect_signature_message(
    server_identity_public_key: &[u8; 32],
    client_public_key: &[u8; 32],
    account_id: &str,
    challenge: &[u8],
) -> Vec<u8> {
    let mut message =
        Vec::with_capacity(CONNECT_SIGNATURE_DOMAIN.len() + 32 + 32 + 4 + account_id.len() + 32);

    message.extend_from_slice(CONNECT_SIGNATURE_DOMAIN);
    message.extend_from_slice(server_identity_public_key);
    message.extend_from_slice(client_public_key);
    message.extend_from_slice(&(account_id.len() as u32).to_be_bytes());
    message.extend_from_slice(account_id.as_bytes());
    message.extend_from_slice(challenge);

    message
}

impl Default for CryptoService {
    fn default() -> Self {
        Self::new(ServerIdentity::from_seed([42; 32]))
    }
}
