// SPDX-License-Identifier: MIT OR Apache-2.0
//! Profiles: the line under the name, the biography, the colour, the custom status and the two
//! pictures. The server can read all of it; it is shown to whoever shares a workspace.

use agora_core::UserId;
use agora_protocol::{Picture, Profile, UserStatus};
use sqlx::Row;

use crate::{rows, Result, Store};

impl Store {
    pub async fn profile(&self, id: UserId) -> Result<Option<Profile>> {
        let row = sqlx::query(concat!(
            "SELECT ",
            rows::user_columns!("users", ""),
            ", title, bio FROM users WHERE id = ?"
        ))
        .bind(id.0)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| {
            Ok(Profile {
                user: rows::user(&r, "")?,
                title: r.try_get("title")?,
                bio: r.try_get("bio")?,
            })
        })
        .transpose()
    }

    /// Change the display name and, when given, the title, biography and colour.
    pub async fn update_profile(
        &self,
        id: UserId,
        display_name: &str,
        title: Option<&str>,
        bio: Option<&str>,
        color: Option<u8>,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE users SET display_name = ?, title = COALESCE(?, title),
             bio = COALESCE(?, bio), color = COALESCE(?, color) WHERE id = ?",
        )
        .bind(display_name)
        .bind(title)
        .bind(bio)
        .bind(color)
        .bind(id.0)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Set the custom status; an empty one clears it.
    pub async fn set_status(&self, id: UserId, status: &UserStatus) -> Result<()> {
        sqlx::query(
            "UPDATE users SET status_emoji = ?, status_text = ?, status_until = ?, status_busy = ?
             WHERE id = ?",
        )
        .bind(&status.emoji)
        .bind(&status.text)
        .bind(status.until)
        .bind(status.busy)
        .bind(id.0)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Replace a picture (its media type and bytes), or remove it with `None`. `version` marks
    /// the new one.
    pub async fn set_picture(
        &self,
        id: UserId,
        which: Picture,
        picture: Option<(&str, &[u8])>,
        version: i64,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        match picture {
            Some((mime, data)) => {
                sqlx::query(
                    "INSERT INTO user_pictures (user_id, kind, mime, data) VALUES (?, ?, ?, ?)
                     ON CONFLICT (user_id, kind) DO UPDATE SET mime = excluded.mime, data = excluded.data",
                )
                .bind(id.0)
                .bind(which.path())
                .bind(mime)
                .bind(data)
                .execute(&mut *tx)
                .await?;
            }
            None => {
                sqlx::query("DELETE FROM user_pictures WHERE user_id = ? AND kind = ?")
                    .bind(id.0)
                    .bind(which.path())
                    .execute(&mut *tx)
                    .await?;
            }
        }
        let version = if picture.is_some() { version } else { 0 };
        sqlx::query(match which {
            Picture::Avatar => "UPDATE users SET avatar = ? WHERE id = ?",
            Picture::Banner => "UPDATE users SET banner = ? WHERE id = ?",
        })
        .bind(version)
        .bind(id.0)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// A picture's media type and bytes.
    pub async fn picture(&self, id: UserId, which: Picture) -> Result<Option<(String, Vec<u8>)>> {
        Ok(
            sqlx::query_as("SELECT mime, data FROM user_pictures WHERE user_id = ? AND kind = ?")
                .bind(id.0)
                .bind(which.path())
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// Whether `viewer` may see `other`'s profile: it is their own, or they share a workspace.
    pub async fn sees_profile(&self, viewer: UserId, other: UserId) -> Result<bool> {
        if viewer == other {
            return Ok(true);
        }
        let shared: i64 = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM workspace_members a
             JOIN workspace_members b ON b.workspace_id = a.workspace_id
             WHERE a.user_id = ? AND b.user_id = ?)",
        )
        .bind(viewer.0)
        .bind(other.0)
        .fetch_one(&self.pool)
        .await?;
        Ok(shared != 0)
    }
}
