//! End-to-end encryption state: devices, each conversation's MLS epoch and GroupInfo, and its
//! encrypted log. Nothing here can decrypt anything; the server only keeps the order.

use agora_core::{ChannelId, MessageId, UserId};
use agora_protocol::{MlsKind, Timestamp};
use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection};

use crate::{Result, Store, StoreError};

/// A stored log entry.
#[derive(Clone, Debug)]
pub struct LogEntry {
    pub seq: i64,
    pub epoch: u64,
    pub kind: MlsKind,
    pub author: UserId,
    pub message: Option<MessageId>,
    pub data: Vec<u8>,
}

fn epoch_of(v: i64) -> Result<u64> {
    u64::try_from(v).map_err(|_| StoreError::Corrupt("negative epoch".into()))
}

fn epoch_sql(v: u64) -> Result<i64> {
    i64::try_from(v).map_err(|_| StoreError::StaleEpoch)
}

/// Fail with [`StoreError::StaleEpoch`] unless `channel`'s group is at `epoch`.
pub(crate) async fn check_epoch(
    tx: &mut SqliteConnection,
    channel: ChannelId,
    epoch: u64,
) -> Result<()> {
    let current: Option<i64> =
        sqlx::query_scalar("SELECT epoch FROM mls_groups WHERE channel_id = ?")
            .bind(channel.0)
            .fetch_optional(&mut *tx)
            .await?;
    match current {
        Some(c) if epoch_of(c)? == epoch => Ok(()),
        _ => Err(StoreError::StaleEpoch),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn append(
    tx: &mut SqliteConnection,
    channel: ChannelId,
    epoch: u64,
    kind: &str,
    author: UserId,
    message: Option<MessageId>,
    data: &[u8],
    now: Timestamp,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "INSERT INTO mls_log (channel_id, epoch, kind, author_id, message_id, data, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING seq",
    )
    .bind(channel.0)
    .bind(epoch_sql(epoch)?)
    .bind(kind)
    .bind(author.0)
    .bind(message.map(|m| m.0))
    .bind(data)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?)
}

/// How long a signed-out device stays in its conversations, so signing back in on the same
/// computer picks up where it left off.
pub const DETACHED_DEVICE_DAYS: i64 = 90;

/// One of a person's devices, for them to review and remove.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnDevice {
    pub public_key: Vec<u8>,
    pub created_at: Timestamp,
    pub last_seen_at: Timestamp,
    pub session_id: Option<i64>,
}

impl Store {
    /// A person's devices that still count (signed in, or signed out recently), newest first.
    pub async fn own_devices(&self, user: UserId, now: Timestamp) -> Result<Vec<OwnDevice>> {
        let rows: Vec<(Vec<u8>, i64, i64, Option<i64>)> = sqlx::query_as(
            "SELECT d.public_key, d.created_at, d.last_seen_at, d.session_id FROM devices d
             LEFT JOIN sessions s ON s.id = d.session_id
             WHERE d.user_id = ? AND (s.expires_at > ? OR (d.session_id IS NULL AND d.last_seen_at > ?))
             ORDER BY d.last_seen_at DESC",
        )
        .bind(user.0)
        .bind(now)
        .bind(now.saturating_sub(DETACHED_DEVICE_DAYS * 86_400_000))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(public_key, created_at, last_seen_at, session_id)| OwnDevice {
                    public_key,
                    created_at,
                    last_seen_at,
                    session_id,
                },
            )
            .collect())
    }

    /// Remove one of `user`'s devices. Its session, if any, is deleted too (it is signed out);
    /// that session id is returned so its sockets can be closed. `None` if no such device.
    pub async fn remove_device(
        &self,
        user: UserId,
        public_key: &[u8],
    ) -> Result<Option<Option<i64>>> {
        let mut tx = self.pool.begin().await?;
        let session: Option<Option<i64>> = sqlx::query_scalar(
            "DELETE FROM devices WHERE user_id = ? AND public_key = ? RETURNING session_id",
        )
        .bind(user.0)
        .bind(public_key)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(Some(id)) = session {
            sqlx::query("DELETE FROM sessions WHERE id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(session)
    }

    /// Record the device of a session. A device seen before (same user) moves to this session;
    /// a session that had another device loses it. [`StoreError::Conflict`] if the key belongs
    /// to someone else.
    pub async fn register_device(
        &self,
        session: i64,
        user: UserId,
        public_key: &[u8],
        now: Timestamp,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        let owner: Option<i64> =
            sqlx::query_scalar("SELECT user_id FROM devices WHERE public_key = ?")
                .bind(public_key)
                .fetch_optional(&mut *tx)
                .await?;
        if owner.is_some_and(|o| o != user.0) {
            return Err(StoreError::Conflict);
        }
        sqlx::query("DELETE FROM devices WHERE session_id = ? AND public_key <> ?")
            .bind(session)
            .bind(public_key)
            .execute(&mut *tx)
            .await?;
        if owner.is_some() {
            sqlx::query("UPDATE devices SET session_id = ?, last_seen_at = ? WHERE public_key = ?")
                .bind(session)
                .bind(now)
                .bind(public_key)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query(
                "INSERT INTO devices (public_key, user_id, session_id, created_at, last_seen_at) VALUES (?, ?, ?, ?, ?)",
            )
            .bind(public_key)
            .bind(user.0)
            .bind(session)
            .bind(now)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// The device key of a session, once registered.
    pub async fn session_device(&self, session: i64) -> Result<Option<Vec<u8>>> {
        Ok(
            sqlx::query_scalar("SELECT public_key FROM devices WHERE session_id = ?")
                .bind(session)
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// Unused key packages of one ciphersuite that a device has published.
    pub async fn key_package_count(&self, device: &[u8], suite: u16) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "SELECT COUNT(*) FROM key_packages WHERE device_key = ? AND suite = ?",
        )
        .bind(device)
        .bind(i64::from(suite))
        .fetch_one(&self.pool)
        .await?)
    }

    /// Store key packages, each with the ciphersuite code it was built for.
    pub async fn add_key_packages(
        &self,
        device: &[u8],
        packages: &[(u16, Vec<u8>)],
        now: Timestamp,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for (suite, data) in packages {
            sqlx::query(
                "INSERT INTO key_packages (device_key, data, created_at, suite) VALUES (?, ?, ?, ?)",
            )
            .bind(device)
            .bind(data)
            .bind(now)
            .bind(i64::from(*suite))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Take (and delete) a device's oldest key package of one ciphersuite.
    pub async fn claim_key_package(&self, device: &[u8], suite: u16) -> Result<Option<Vec<u8>>> {
        Ok(sqlx::query_scalar(
            "DELETE FROM key_packages WHERE id = (SELECT id FROM key_packages WHERE device_key = ? AND suite = ? ORDER BY id LIMIT 1)
             RETURNING data",
        )
        .bind(device)
        .bind(i64::from(suite))
        .fetch_optional(&self.pool)
        .await?)
    }

    /// The Welcome waiting for a device in a conversation, with the log entry it came with.
    pub async fn welcome(
        &self,
        channel: ChannelId,
        device: &[u8],
    ) -> Result<Option<(i64, Vec<u8>)>> {
        let row =
            sqlx::query("SELECT seq, data FROM welcomes WHERE channel_id = ? AND device_key = ?")
                .bind(channel.0)
                .bind(device)
                .fetch_optional(&self.pool)
                .await?;
        row.map(|r| Ok((r.try_get("seq")?, r.try_get("data")?)))
            .transpose()
    }

    /// The devices of live sessions of these users.
    pub async fn devices(
        &self,
        users: &[UserId],
        now: Timestamp,
    ) -> Result<Vec<(UserId, Vec<u8>)>> {
        let mut out = Vec::new();
        for chunk in users.chunks(500) {
            let mut q: QueryBuilder<Sqlite> = QueryBuilder::new(
                "SELECT d.user_id, d.public_key FROM devices d LEFT JOIN sessions s ON s.id = d.session_id
                 WHERE (s.expires_at > ",
            );
            q.push_bind(now);
            q.push(" OR (d.session_id IS NULL AND d.last_seen_at > ");
            q.push_bind(now.saturating_sub(DETACHED_DEVICE_DAYS * 86_400_000));
            q.push(")) AND d.user_id IN (");
            let mut sep = q.separated(", ");
            for u in chunk {
                sep.push_bind(u.0);
            }
            q.push(") ORDER BY d.user_id, d.created_at");
            for r in q.build().fetch_all(&self.pool).await? {
                out.push((UserId(r.try_get("user_id")?), r.try_get("public_key")?));
            }
        }
        Ok(out)
    }

    /// A conversation's epoch and latest GroupInfo, once its group exists.
    pub async fn mls_group(&self, channel: ChannelId) -> Result<Option<(u64, Vec<u8>)>> {
        let row = sqlx::query("SELECT epoch, group_info FROM mls_groups WHERE channel_id = ?")
            .bind(channel.0)
            .fetch_optional(&self.pool)
            .await?;
        row.map(|r| Ok((epoch_of(r.try_get("epoch")?)?, r.try_get("group_info")?)))
            .transpose()
    }

    /// The newest log entry of a conversation, 0 for none.
    pub async fn mls_last_seq(&self, channel: ChannelId) -> Result<i64> {
        let seq: Option<i64> =
            sqlx::query_scalar("SELECT MAX(seq) FROM mls_log WHERE channel_id = ?")
                .bind(channel.0)
                .fetch_one(&self.pool)
                .await?;
        Ok(seq.unwrap_or(0))
    }

    /// Start a conversation's group at `epoch`. [`StoreError::Conflict`] if it has one.
    pub async fn create_mls_group(
        &self,
        channel: ChannelId,
        epoch: u64,
        group_info: &[u8],
        now: Timestamp,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO mls_groups (channel_id, epoch, group_info, updated_at) VALUES (?, ?, ?, ?)",
        )
        .bind(channel.0)
        .bind(epoch_sql(epoch)?)
        .bind(group_info)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| match crate::conflict(e) {
            // A primary-key clash is the same thing as a unique one here.
            StoreError::Database(sqlx::Error::Database(db)) if db.is_unique_violation() => {
                StoreError::Conflict
            }
            other => other,
        })?;
        Ok(())
    }

    /// Append a commit made at `epoch` and move the conversation to `epoch + 1` with its new
    /// GroupInfo, atomically. [`StoreError::StaleEpoch`] if another commit got there first.
    /// A `welcome` goes to each listed device, to let it in when it next comes online.
    #[allow(clippy::too_many_arguments)]
    pub async fn mls_commit(
        &self,
        channel: ChannelId,
        epoch: u64,
        commit: &[u8],
        group_info: &[u8],
        welcome: Option<(&[u8], &[Vec<u8>])>,
        author: UserId,
        now: Timestamp,
    ) -> Result<i64> {
        let mut tx = self.pool.begin().await?;
        let next = epoch.checked_add(1).ok_or(StoreError::StaleEpoch)?;
        let moved = sqlx::query(
            "UPDATE mls_groups SET epoch = ?, group_info = ?, updated_at = ? WHERE channel_id = ? AND epoch = ?",
        )
        .bind(epoch_sql(next)?)
        .bind(group_info)
        .bind(now)
        .bind(channel.0)
        .bind(epoch_sql(epoch)?)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if moved == 0 {
            return Err(StoreError::StaleEpoch);
        }
        let seq = append(&mut tx, channel, epoch, "commit", author, None, commit, now).await?;
        if let Some((data, devices)) = welcome {
            for device in devices {
                sqlx::query(
                    "INSERT INTO welcomes (channel_id, device_key, seq, data) VALUES (?, ?, ?, ?)
                     ON CONFLICT(channel_id, device_key) DO UPDATE SET seq = excluded.seq, data = excluded.data",
                )
                .bind(channel.0)
                .bind(device)
                .bind(seq)
                .bind(data)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(seq)
    }

    /// Up to `limit` log entries after `after`, oldest first, and whether more follow.
    pub async fn mls_log(
        &self,
        channel: ChannelId,
        after: i64,
        limit: u32,
    ) -> Result<(Vec<LogEntry>, bool)> {
        let limit = limit.max(1);
        let rows = sqlx::query(
            "SELECT seq, epoch, kind, author_id, message_id, data FROM mls_log
             WHERE channel_id = ? AND seq > ? ORDER BY seq ASC LIMIT ?",
        )
        .bind(channel.0)
        .bind(after)
        .bind(i64::from(limit) + 1)
        .fetch_all(&self.pool)
        .await?;
        let shown = usize::try_from(limit).unwrap_or(usize::MAX);
        let has_more = rows.len() > shown;
        let entries = rows
            .iter()
            .take(shown)
            .map(|r| {
                let kind: String = r.try_get("kind")?;
                Ok(LogEntry {
                    seq: r.try_get("seq")?,
                    epoch: epoch_of(r.try_get("epoch")?)?,
                    kind: if kind == "commit" {
                        MlsKind::Commit
                    } else {
                        MlsKind::Message
                    },
                    author: UserId(r.try_get("author_id")?),
                    message: crate::rows::opt_message_id(r.try_get("message_id")?),
                    data: r.try_get("data")?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok((entries, has_more))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod device_upgrade_tests {
    use super::*;

    /// Rebuilding `devices` must not cascade into key packages and welcomes, and a device then
    /// survives the end of its session.
    #[tokio::test]
    async fn upgrade_keeps_key_packages_and_logout_keeps_the_device() {
        let dir = tempfile::tempdir().unwrap();
        let migrations = dir.path().join("old");
        std::fs::create_dir(&migrations).unwrap();
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        for entry in std::fs::read_dir(&source).unwrap() {
            let name = entry.unwrap().file_name();
            if name.to_string_lossy().as_ref() < "0009" {
                std::fs::copy(source.join(&name), migrations.join(&name)).unwrap();
            }
        }
        let db = format!("sqlite://{}", dir.path().join("old.db").display());
        let options = db
            .parse::<sqlx::sqlite::SqliteConnectOptions>()
            .unwrap()
            .create_if_missing(true)
            .foreign_keys(true);
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        sqlx::migrate::Migrator::new(migrations.as_path())
            .await
            .unwrap()
            .run(&pool)
            .await
            .unwrap();
        for q in [
            "INSERT INTO users (id, username, display_name, password_hash, created_at) VALUES (1, 'ana', 'Ana', 'h', 1)",
            "INSERT INTO sessions (id, token_hash, user_id, created_at, expires_at, last_seen_at) VALUES (7, x'09', 1, 1, 9999999999999, 1)",
            "INSERT INTO devices (public_key, user_id, session_id, created_at) VALUES (x'AA', 1, 7, 5)",
            "INSERT INTO key_packages (device_key, data, created_at) VALUES (x'AA', x'01', 5)",
        ] {
            sqlx::query(q).execute(&pool).await.unwrap();
        }
        pool.close().await;

        let store = Store::open(&db).await.unwrap();
        assert_eq!(store.key_package_count(&[0xAA], 1).await.unwrap(), 1);
        sqlx::query("DELETE FROM sessions WHERE id = 7")
            .execute(store.pool())
            .await
            .unwrap();
        let devices = store.own_devices(UserId(1), 10).await.unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].session_id, None);
        assert_eq!(store.devices(&[UserId(1)], 10).await.unwrap().len(), 1);
        // Long after it was last seen, it no longer counts.
        let later = 5 + DETACHED_DEVICE_DAYS * 86_400_000 + 1;
        assert!(store.devices(&[UserId(1)], later).await.unwrap().is_empty());
        assert_eq!(
            store.remove_device(UserId(1), &[0xAA]).await.unwrap(),
            Some(None)
        );
        assert_eq!(store.key_package_count(&[0xAA], 1).await.unwrap(), 0);
        store.close().await;
    }
}
