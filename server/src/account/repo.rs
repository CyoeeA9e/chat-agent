use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::Row;
use uuid::Uuid;

use crate::account::model::{Account, DeviceKey};
use crate::error::{Result, ServerError};
use crate::protocol::dto::{AccountDto, AccountType, UserDto};
use crate::storage::SqliteDatabase;

#[derive(Debug, Clone)]
pub struct AccountStore {
    database: SqliteDatabase,
}

impl AccountStore {
    pub fn new(database: SqliteDatabase) -> Self {
        Self { database }
    }

    pub async fn contains_account(&self, account_id: &str) -> bool {
        self.contains_account_result(account_id)
            .await
            .unwrap_or(false)
    }

    async fn contains_account_result(&self, account_id: &str) -> Result<bool> {
        let exists: i64 = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM accounts WHERE id = ?1)")
            .bind(account_id)
            .fetch_one(self.database.pool())
            .await?;

        Ok(exists != 0)
    }

    pub async fn register_account(
        &self,
        account_id: String,
        display_name: String,
        account_type: AccountType,
        public_key: [u8; 32],
        fingerprint: String,
    ) -> Result<AccountDto> {
        validate_account_id(&account_id)?;
        validate_display_name(&display_name)?;

        if self.contains_account_result(&account_id).await? {
            return Err(ServerError::AccountAlreadyExists);
        }

        let created_at_ms = now_millis();
        let device_key_id = Uuid::new_v4().to_string();
        let mut tx = self.database.pool().begin().await?;

        sqlx::query(
            "INSERT INTO accounts (id, display_name, account_type, created_at_ms, disabled_at_ms)
             VALUES (?1, ?2, ?3, ?4, NULL)",
        )
        .bind(&account_id)
        .bind(&display_name)
        .bind(account_type_to_str(account_type))
        .bind(created_at_ms as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_account_insert_error)?;
        sqlx::query(
            "INSERT INTO device_keys
                (id, account_id, public_key, fingerprint, created_at_ms, revoked_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
        )
        .bind(device_key_id)
        .bind(&account_id)
        .bind(public_key.to_vec())
        .bind(&fingerprint)
        .bind(created_at_ms as i64)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        Ok(AccountDto {
            account_id,
            display_name,
            account_type,
            primary_key_fingerprint: fingerprint,
            created_at_ms,
        })
    }

    pub async fn get_account(&self, account_id: &str) -> Result<Account> {
        let row = sqlx::query(
            "SELECT id, display_name, account_type, created_at_ms, disabled_at_ms
                 FROM accounts
                 WHERE id = ?1 AND disabled_at_ms IS NULL",
        )
        .bind(account_id)
        .fetch_optional(self.database.pool())
        .await?;

        row.map(|row| Account {
            id: row.get("id"),
            display_name: row.get("display_name"),
            account_type: parse_account_type(row.get("account_type")),
            created_at_ms: row.get::<i64, _>("created_at_ms") as u64,
            disabled_at_ms: row
                .get::<Option<i64>, _>("disabled_at_ms")
                .map(|value| value as u64),
        })
        .ok_or(ServerError::AccountNotFound)
    }

    pub async fn get_primary_device_key(&self, account_id: &str) -> Result<DeviceKey> {
        let row = sqlx::query(
            "SELECT id, account_id, public_key, fingerprint, created_at_ms, revoked_at_ms
                 FROM device_keys
                 WHERE account_id = ?1 AND revoked_at_ms IS NULL
                 ORDER BY created_at_ms ASC
                 LIMIT 1",
        )
        .bind(account_id)
        .fetch_optional(self.database.pool())
        .await?;

        let Some(row) = row else {
            return Err(ServerError::AccountNotFound);
        };
        let public_key = row.get::<Vec<u8>, _>("public_key");
        let public_key: [u8; 32] = public_key.try_into().map_err(|_| {
            ServerError::InvalidRequest("stored public key has invalid length".to_string())
        })?;

        Ok(DeviceKey {
            id: row.get("id"),
            account_id: row.get("account_id"),
            public_key,
            fingerprint: row.get("fingerprint"),
            created_at_ms: row.get::<i64, _>("created_at_ms") as u64,
            revoked_at_ms: row
                .get::<Option<i64>, _>("revoked_at_ms")
                .map(|value| value as u64),
        })
    }

    pub async fn list_accounts(&self, limit: Option<usize>) -> Result<Vec<UserDto>> {
        let limit = limit.unwrap_or(200).clamp(1, 1000);
        let rows = sqlx::query(
            "SELECT id, display_name, account_type, created_at_ms
             FROM accounts
             WHERE disabled_at_ms IS NULL
             ORDER BY created_at_ms ASC, id ASC
             LIMIT ?1",
        )
        .bind(limit as i64)
        .fetch_all(self.database.pool())
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| UserDto {
                account_id: row.get("id"),
                display_name: row.get("display_name"),
                account_type: parse_account_type(row.get("account_type")),
                created_at_ms: row.get::<i64, _>("created_at_ms") as u64,
                online: false,
            })
            .collect())
    }
}

fn account_type_to_str(account_type: AccountType) -> &'static str {
    match account_type {
        AccountType::User => "user",
        AccountType::Bot => "bot",
    }
}

fn parse_account_type(value: String) -> AccountType {
    match value.as_str() {
        "bot" => AccountType::Bot,
        _ => AccountType::User,
    }
}

fn map_account_insert_error(error: sqlx::Error) -> ServerError {
    match &error {
        sqlx::Error::Database(database_error) if database_error.is_unique_violation() => {
            ServerError::AccountAlreadyExists
        }
        _ => ServerError::Sqlx(error),
    }
}

fn validate_account_id(account_id: &str) -> Result<()> {
    let valid = !account_id.is_empty()
        && account_id.len() <= 64
        && account_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'));

    if valid {
        Ok(())
    } else {
        Err(ServerError::InvalidRequest(
            "account_id must use ascii letters, digits, '.', '-' or '_'".to_string(),
        ))
    }
}

fn validate_display_name(display_name: &str) -> Result<()> {
    if display_name.trim().is_empty() || display_name.len() > 80 {
        return Err(ServerError::InvalidRequest(
            "display_name must be 1..=80 bytes".to_string(),
        ));
    }

    Ok(())
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time is before unix epoch")
        .as_millis() as u64
}
