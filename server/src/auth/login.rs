use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use rand_core::{OsRng, RngCore};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::account::AccountStore;
use crate::error::{Result, ServerError};
use crate::protocol::dto::{LoginBeginRequest, LoginChallengeDto, LoginFinishRequest, SessionDto};

#[derive(Debug, Clone)]
struct LoginChallenge {
    account_id: String,
    challenge: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct AuthService {
    accounts: AccountStore,
    challenges: Arc<RwLock<HashMap<String, LoginChallenge>>>,
}

impl AuthService {
    pub fn new(accounts: AccountStore) -> Self {
        Self {
            accounts,
            challenges: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn begin_login(&self, request: LoginBeginRequest) -> Result<LoginChallengeDto> {
        self.accounts.get_account(&request.account_id).await?;
        let challenge_id = Uuid::new_v4().to_string();
        let mut challenge = vec![0_u8; 32];
        OsRng.fill_bytes(&mut challenge);

        self.challenges.write().await.insert(
            challenge_id.clone(),
            LoginChallenge {
                account_id: request.account_id.clone(),
                challenge: challenge.clone(),
            },
        );

        Ok(LoginChallengeDto {
            challenge_id,
            account_id: request.account_id,
            challenge: STANDARD.encode(challenge),
        })
    }

    pub async fn finish_login(&self, request: LoginFinishRequest) -> Result<SessionDto> {
        let challenge = self
            .challenges
            .write()
            .await
            .remove(&request.challenge_id)
            .ok_or(ServerError::ChallengeNotFound)?;
        let device_key = self
            .accounts
            .get_primary_device_key(&challenge.account_id)
            .await?;
        let verifying_key = VerifyingKey::from_bytes(&device_key.public_key)
            .map_err(|_| ServerError::InvalidPublicKey)?;
        let signature_bytes = STANDARD
            .decode(request.signature)
            .map_err(|_| ServerError::InvalidSignature)?;
        let signature =
            Signature::from_slice(&signature_bytes).map_err(|_| ServerError::InvalidSignature)?;

        verifying_key
            .verify(&challenge.challenge, &signature)
            .map_err(|_| ServerError::InvalidSignature)?;

        Ok(SessionDto {
            session_id: Uuid::new_v4().to_string(),
            account_id: challenge.account_id,
        })
    }
}
