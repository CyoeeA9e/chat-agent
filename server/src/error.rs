use thiserror::Error;

pub type Result<T> = std::result::Result<T, ServerError>;

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("account already exists")]
    AccountAlreadyExists,
    #[error("account not found")]
    AccountNotFound,
    #[error("challenge not found or expired")]
    ChallengeNotFound,
    #[error("invalid public key")]
    InvalidPublicKey,
    #[error("invalid signature")]
    InvalidSignature,
    #[error("invalid crypto session")]
    InvalidCryptoSession,
    #[error("invalid encrypted payload")]
    InvalidEncryptedPayload,
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("sqlite error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl ServerError {
    pub fn code(&self) -> &'static str {
        match self {
            ServerError::AccountAlreadyExists => "account_already_exists",
            ServerError::AccountNotFound => "account_not_found",
            ServerError::ChallengeNotFound => "challenge_not_found",
            ServerError::InvalidPublicKey => "invalid_public_key",
            ServerError::InvalidSignature => "invalid_signature",
            ServerError::InvalidCryptoSession => "invalid_crypto_session",
            ServerError::InvalidEncryptedPayload => "invalid_encrypted_payload",
            ServerError::InvalidRequest(_) => "invalid_request",
            ServerError::Sqlx(_) => "sqlite_error",
            ServerError::Io(_) => "io_error",
            ServerError::Json(_) => "json_error",
        }
    }
}

impl From<botchat_sdk::SdkError> for ServerError {
    fn from(error: botchat_sdk::SdkError) -> Self {
        match error {
            botchat_sdk::SdkError::InvalidPublicKey => ServerError::InvalidPublicKey,
            botchat_sdk::SdkError::InvalidSignature => ServerError::InvalidSignature,
            botchat_sdk::SdkError::InvalidCryptoSession => ServerError::InvalidCryptoSession,
            botchat_sdk::SdkError::InvalidEncryptedPayload => ServerError::InvalidEncryptedPayload,
            botchat_sdk::SdkError::InvalidRequest(message) => ServerError::InvalidRequest(message),
            botchat_sdk::SdkError::Remote { code, message } => {
                ServerError::InvalidRequest(format!("remote error {code}: {message}"))
            }
            botchat_sdk::SdkError::Io(error) => ServerError::Io(error),
            botchat_sdk::SdkError::Json(error) => ServerError::Json(error),
        }
    }
}
