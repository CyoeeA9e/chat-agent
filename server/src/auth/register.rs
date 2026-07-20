use crate::account::AccountStore;
use crate::crypto::identity::{fingerprint_public_key, parse_public_key};
use crate::error::{Result, ServerError};
use crate::protocol::dto::{AccountDto, RegisterRequest};

#[derive(Debug, Clone)]
pub struct RegistrationService {
    accounts: AccountStore,
}

impl RegistrationService {
    pub fn new(accounts: AccountStore) -> Self {
        Self { accounts }
    }

    pub async fn register(&self, request: RegisterRequest) -> Result<AccountDto> {
        let public_key = parse_public_key(&request.public_key)?;
        let fingerprint = fingerprint_public_key(&public_key);

        if self.accounts.contains_account(&request.account_id).await {
            return Err(ServerError::AccountAlreadyExists);
        }

        self.accounts
            .register_account(
                request.account_id,
                request.display_name,
                request.account_type,
                public_key,
                fingerprint,
            )
            .await
    }
}
