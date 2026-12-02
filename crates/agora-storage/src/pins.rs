//! Pinned messages (shared by a channel) and saved messages (private to a person).
//!
//! Only ids and times are stored. The text of a message stays in the conversation's encrypted
//! log, so marking a message tells the server which one, never what it says.

use agora_core::{ChannelId, MessageId, UserId, WorkspaceId};
use agora_protocol::{Message, Timestamp};
use sqlx::{QueryBuilder, Sqlite};

use crate::messages::{message, MESSAGE_SELECT};
use crate::{Result, Store};

/// A pinned message with who pinned it and when.
#[derive(Clone, Debug)]
pub struct PinRow {
    pub message: Message,
    pub pinned_by: Option<UserId>,
    pub pinned_at: Timestamp,
}

impl Store {
    /// Pin a message. `Ok(false)` when it was already pinned.
    pub async fn pin_message(
        &self,
        channel: ChannelId,
        message: MessageId,
        by: UserId,
        now: Timestamp,
    ) -> Result<bool> {
        let done = sqlx::query(
            "INSERT OR IGNORE INTO pinned_messages (message_id, channel_id, pinned_by, pinned_at)
             VALUES (?, ?, ?, ?)",
        )
        .bind(message.0)
        .bind(channel.0)
        .bind(by.0)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    /// Remove a pin. `Ok(false)` when the message was not pinned.
    pub async fn unpin_message(&self, message: MessageId) -> Result<bool> {
        let done = sqlx::query("DELETE FROM pinned_messages WHERE message_id = ?")
            .bind(message.0)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    /// How many messages a channel has pinned.
    pub async fn pin_count(&self, channel: ChannelId) -> Result<i64> {
        Ok(
            sqlx::query_scalar("SELECT COUNT(*) FROM pinned_messages WHERE channel_id = ?")
                .bind(channel.0)
                .fetch_one(&self.pool)
                .await?,
        )
    }

    /// A channel's pins, the most recently pinned first.
    pub async fn pins(&self, channel: ChannelId) -> Result<Vec<PinRow>> {
        let marks: Vec<(i64, Option<i64>, i64)> = sqlx::query_as(
            "SELECT p.message_id, p.pinned_by, p.pinned_at FROM pinned_messages p
             JOIN messages m ON m.id = p.message_id
             WHERE p.channel_id = ? AND m.deleted_at IS NULL
             ORDER BY p.pinned_at DESC, p.message_id DESC",
        )
        .bind(channel.0)
        .fetch_all(&self.pool)
        .await?;
        if marks.is_empty() {
            return Ok(Vec::new());
        }
        let mut q: QueryBuilder<Sqlite> = QueryBuilder::new(MESSAGE_SELECT);
        q.push(" WHERE m.id IN (");
        let mut sep = q.separated(", ");
        for (id, _, _) in &marks {
            sep.push_bind(*id);
        }
        q.push(")");
        let rows = q.build().fetch_all(&self.pool).await?;
        let mut messages = rows.iter().map(message).collect::<Result<Vec<_>>>()?;
        self.attach_reactions(&mut messages).await?;
        let mut by_id: std::collections::HashMap<i64, Message> =
            messages.into_iter().map(|m| (m.id.0, m)).collect();
        Ok(marks
            .into_iter()
            .filter_map(|(id, by, at)| {
                by_id.remove(&id).map(|message| PinRow {
                    message,
                    pinned_by: by.map(UserId),
                    pinned_at: at,
                })
            })
            .collect())
    }

    /// Save a message for a person. `Ok(false)` when it was already saved.
    pub async fn save_message(
        &self,
        user: UserId,
        message: MessageId,
        now: Timestamp,
    ) -> Result<bool> {
        let done = sqlx::query(
            "INSERT OR IGNORE INTO saved_messages (user_id, message_id, saved_at) VALUES (?, ?, ?)",
        )
        .bind(user.0)
        .bind(message.0)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn unsave_message(&self, user: UserId, message: MessageId) -> Result<bool> {
        let done = sqlx::query("DELETE FROM saved_messages WHERE user_id = ? AND message_id = ?")
            .bind(user.0)
            .bind(message.0)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    /// How many messages a person has saved.
    pub async fn saved_count(&self, user: UserId) -> Result<i64> {
        Ok(
            sqlx::query_scalar("SELECT COUNT(*) FROM saved_messages WHERE user_id = ?")
                .bind(user.0)
                .fetch_one(&self.pool)
                .await?,
        )
    }

    /// The messages a person saved in a workspace, most recently saved first, limited to what
    /// they can still read (a channel they left or lost access to stays hidden).
    pub async fn saved_messages(
        &self,
        workspace: WorkspaceId,
        user: UserId,
        guest: bool,
        limit: u32,
    ) -> Result<Vec<Message>> {
        let mut q: QueryBuilder<Sqlite> = QueryBuilder::new(MESSAGE_SELECT);
        q.push(" JOIN saved_messages s ON s.message_id = m.id AND s.user_id = ");
        q.push_bind(user.0);
        q.push(" JOIN channels c ON c.id = m.channel_id WHERE c.workspace_id = ");
        q.push_bind(workspace.0);
        q.push(" AND m.deleted_at IS NULL AND (EXISTS (SELECT 1 FROM channel_members cm WHERE cm.channel_id = c.id AND cm.user_id = ");
        q.push_bind(user.0);
        q.push(") OR (c.kind = 'public' AND NOT ");
        q.push_bind(guest);
        q.push(")) ORDER BY s.saved_at DESC, m.id DESC LIMIT ");
        q.push_bind(i64::from(limit));
        let rows = q.build().fetch_all(&self.pool).await?;
        let mut messages = rows.iter().map(message).collect::<Result<Vec<_>>>()?;
        self.attach_reactions(&mut messages).await?;
        Ok(messages)
    }
}
