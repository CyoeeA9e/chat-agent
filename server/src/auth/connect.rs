use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use rand_core::{OsRng, RngCore};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::account::AccountStore;
use crate::crypto::handshake::connect_signature_message;
use crate::crypto::identity::{fingerprint_public_key, parse_public_key};
use crate::error::{Result, ServerError};
use crate::protocol::dto::{
    AccountType, ConnectChallengeDto, ConnectOkDto, ConnectProofRequest, ConnectRequest,
};

#[derive(Debug, Clone)]
struct ConnectChallenge {
    account_id: String,
    display_name: String,
    public_key: [u8; 32],
    public_key_fingerprint: String,
    account_type: AccountType,
    challenge: Vec<u8>,
    created: bool,
}

#[derive(Debug, Clone)]
pub struct ConnectService {
    accounts: AccountStore,
    challenges: Arc<RwLock<HashMap<String, ConnectChallenge>>>,
    server_identity_public_key: [u8; 32],
}

impl ConnectService {
    pub fn new(accounts: AccountStore, server_identity_public_key: [u8; 32]) -> Self {
        Self {
            accounts,
            challenges: Arc::new(RwLock::new(HashMap::new())),
            server_identity_public_key,
        }
    }

    pub async fn begin_connect(&self, request: ConnectRequest) -> Result<ConnectChallengeDto> {
        let public_key = parse_public_key(&request.public_key)?;
        let public_key_fingerprint = fingerprint_public_key(&public_key);
        let account_id = request
            .account_id
            .as_deref()
            .map(str::trim)
            .filter(|account_id| !account_id.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| public_key_fingerprint.clone());
        let display_name = request
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|display_name| !display_name.is_empty())
            .unwrap_or(&account_id)
            .to_string();
        let account_type = request.account_type;
        let account_exists = self.accounts.contains_account(&account_id).await;

        if account_exists {
            let existing_account = self.accounts.get_account(&account_id).await?;

            if existing_account.account_type != account_type {
                return Err(ServerError::InvalidRequest(
                    "account type does not match existing account".to_string(),
                ));
            }

            let existing_key = self.accounts.get_primary_device_key(&account_id).await?;

            if existing_key.public_key != public_key {
                return Err(ServerError::InvalidRequest(
                    "account is already bound to a different public key".to_string(),
                ));
            }
        }

        let challenge_id = Uuid::new_v4().to_string();
        let mut challenge = vec![0_u8; 32];

        OsRng.fill_bytes(&mut challenge);
        self.challenges.write().await.insert(
            challenge_id.clone(),
            ConnectChallenge {
                account_id: account_id.clone(),
                display_name,
                public_key,
                public_key_fingerprint,
                account_type,
                challenge: challenge.clone(),
                created: !account_exists,
            },
        );

        Ok(ConnectChallengeDto {
            challenge_id,
            account_id,
            challenge: STANDARD.encode(challenge),
            account_exists,
        })
    }

    pub async fn finish_connect(&self, request: ConnectProofRequest) -> Result<ConnectOkDto> {
        let challenge = self
            .challenges
            .write()
            .await
            .remove(&request.challenge_id)
            .ok_or(ServerError::ChallengeNotFound)?;
        let signature_bytes = STANDARD
            .decode(request.signature)
            .map_err(|_| ServerError::InvalidSignature)?;
        let signature =
            Signature::from_slice(&signature_bytes).map_err(|_| ServerError::InvalidSignature)?;
        let verifying_key = VerifyingKey::from_bytes(&challenge.public_key)
            .map_err(|_| ServerError::InvalidPublicKey)?;
        let signed_message = connect_signature_message(
            &self.server_identity_public_key,
            &challenge.public_key,
            &challenge.account_id,
            &challenge.challenge,
        );

        verifying_key
            .verify(&signed_message, &signature)
            .map_err(|_| ServerError::InvalidSignature)?;

        if challenge.created {
            self.accounts
                .register_account(
                    challenge.account_id.clone(),
                    challenge.display_name,
                    challenge.account_type,
                    challenge.public_key,
                    challenge.public_key_fingerprint,
                )
                .await?;
        }

        Ok(ConnectOkDto {
            session_id: Uuid::new_v4().to_string(),
            account_id: challenge.account_id,
            account_type: challenge.account_type,
            created: challenge.created,
        })
    }
}
