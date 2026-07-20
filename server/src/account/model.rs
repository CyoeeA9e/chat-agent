use crate::protocol::dto::AccountType;

#[derive(Debug, Clone)]
pub struct Account {
    pub id: String,
    pub display_name: String,
    pub account_type: AccountType,
    pub created_at_ms: u64,
    pub disabled_at_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct DeviceKey {
    pub id: String,
    pub account_id: String,
    pub public_key: [u8; 32],
    pub fingerprint: String,
    pub created_at_ms: u64,
    pub revoked_at_ms: Option<u64>,
}
