use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::Row;
use uuid::Uuid;

use crate::error::{Result, ServerError};
use crate::protocol::dto::{MessageDto, MessagePageDto, TopicDto};
use crate::storage::SqliteDatabase;

#[derive(Debug, Clone)]
pub struct MessageStore {
    database: SqliteDatabase,
}

impl MessageStore {
    pub fn new(database: SqliteDatabase) -> Self {
        Self { database }
    }

    pub async fn append(
        &self,
        topic_id: String,
        target_bot_account_id: Option<String>,
        sender_account_id: String,
        body: String,
    ) -> Result<MessageDto> {
        validate_topic_id(&topic_id)?;
        validate_body(&body)?;

        let id = Uuid::new_v4().to_string();
        let created_at_ms = now_millis();
        sqlx::query(
            "INSERT INTO messages
                (id, topic_id, target_bot_account_id, sender_account_id, body, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(&id)
        .bind(&topic_id)
        .bind(&target_bot_account_id)
        .bind(&sender_account_id)
        .bind(&body)
        .bind(created_at_ms as i64)
        .execute(self.database.pool())
        .await?;

        Ok(MessageDto {
            id,
            topic_id,
            target_bot_account_id,
            sender_account_id,
            body,
            created_at_ms,
        })
    }

    pub async fn list(
        &self,
        topic_id: String,
        target_bot_account_id: Option<String>,
        limit: Option<usize>,
        before_message_id: Option<String>,
    ) -> Result<MessagePageDto> {
        validate_topic_id(&topic_id)?;

        let limit = limit.unwrap_or(50).clamp(1, 100);
        let end_sequence = if let Some(before_message_id) = before_message_id {
            sqlx::query_scalar::<_, i64>(
                "SELECT sequence FROM messages WHERE topic_id = ?1 AND id = ?2",
            )
            .bind(&topic_id)
            .bind(before_message_id)
            .fetch_optional(self.database.pool())
            .await?
            .unwrap_or(i64::MAX)
        } else {
            i64::MAX
        };
        let rows = if let Some(target_bot_account_id) = target_bot_account_id {
            sqlx::query(
                "SELECT id, topic_id, target_bot_account_id, sender_account_id, body, created_at_ms
                 FROM messages
                 WHERE topic_id = ?1
                    AND sequence < ?2
                    AND (target_bot_account_id = ?3 OR sender_account_id = ?3)
                 ORDER BY sequence DESC
                 LIMIT ?4",
            )
            .bind(&topic_id)
            .bind(end_sequence)
            .bind(target_bot_account_id)
            .bind((limit + 1) as i64)
            .fetch_all(self.database.pool())
            .await?
        } else {
            sqlx::query(
                "SELECT id, topic_id, target_bot_account_id, sender_account_id, body, created_at_ms
             FROM messages
             WHERE topic_id = ?1 AND sequence < ?2
             ORDER BY sequence DESC
             LIMIT ?3",
            )
            .bind(&topic_id)
            .bind(end_sequence)
            .bind((limit + 1) as i64)
            .fetch_all(self.database.pool())
            .await?
        };
        let has_more = rows.len() > limit;
        let mut page_messages = rows
            .into_iter()
            .take(limit)
            .map(|row| MessageDto {
                id: row.get("id"),
                topic_id: row.get("topic_id"),
                target_bot_account_id: row.get("target_bot_account_id"),
                sender_account_id: row.get("sender_account_id"),
                body: row.get("body"),
                created_at_ms: row.get::<i64, _>("created_at_ms") as u64,
            })
            .collect::<Vec<_>>();

        page_messages.reverse();

        Ok(MessagePageDto {
            topic_id,
            messages: page_messages,
            has_more,
        })
    }

    pub async fn list_topics_for_bot(&self, target_bot_account_id: &str) -> Result<Vec<TopicDto>> {
        let rows = sqlx::query(
            "SELECT topic_id
             FROM messages
             WHERE target_bot_account_id = ?1 OR sender_account_id = ?1
             GROUP BY topic_id
             ORDER BY MIN(sequence) ASC, topic_id ASC",
        )
        .bind(target_bot_account_id)
        .fetch_all(self.database.pool())
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| {
                let id: String = row.get("topic_id");

                TopicDto {
                    name: id.clone(),
                    id,
                    kind: "text".to_string(),
                }
            })
            .collect())
    }
}

pub fn validate_topic_id(topic_id: &str) -> Result<()> {
    let valid = !topic_id.is_empty()
        && topic_id.len() <= 128
        && topic_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '/'));

    if valid {
        Ok(())
    } else {
        Err(ServerError::InvalidRequest(
            "topic_id contains unsupported characters".to_string(),
        ))
    }
}

fn validate_body(body: &str) -> Result<()> {
    if body.trim().is_empty() {
        return Err(ServerError::InvalidRequest(
            "message body cannot be empty".to_string(),
        ));
    }

    if body.len() > 16 * 1024 {
        return Err(ServerError::InvalidRequest(
            "message body is too large".to_string(),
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
