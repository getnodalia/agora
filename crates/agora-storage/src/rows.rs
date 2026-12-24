//! Converting rows into protocol types.

use agora_core::{ChannelKind, MessageId, Role, UserId};
use agora_protocol::{User, UserStatus};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;

use crate::{Result, StoreError};

pub(crate) fn user(row: &SqliteRow, prefix: &str) -> Result<User> {
    Ok(User {
        id: UserId(row.try_get(format!("{prefix}id").as_str())?),
        username: row.try_get(format!("{prefix}username").as_str())?,
        display_name: row.try_get(format!("{prefix}display_name").as_str())?,
        avatar: row.try_get(format!("{prefix}avatar").as_str())?,
        banner: row.try_get(format!("{prefix}banner").as_str())?,
        color: row.try_get(format!("{prefix}color").as_str())?,
        status: status(row, prefix)?,
    })
}

/// The columns [`user`] reads, from the table alias `$alias`, each named with `$prefix`.
macro_rules! user_columns {
    ($alias:literal, $prefix:literal) => {
        concat!(
            $alias,
            ".id AS ",
            $prefix,
            "id, ",
            $alias,
            ".username AS ",
            $prefix,
            "username, ",
            $alias,
            ".display_name AS ",
            $prefix,
            "display_name, ",
            $alias,
            ".avatar AS ",
            $prefix,
            "avatar, ",
            $alias,
            ".banner AS ",
            $prefix,
            "banner, ",
            $alias,
            ".color AS ",
            $prefix,
            "color, ",
            $alias,
            ".status_emoji AS ",
            $prefix,
            "status_emoji, ",
            $alias,
            ".status_text AS ",
            $prefix,
            "status_text, ",
            $alias,
            ".status_until AS ",
            $prefix,
            "status_until, ",
            $alias,
            ".status_busy AS ",
            $prefix,
            "status_busy"
        )
    };
}
pub(crate) use user_columns;

fn status(row: &SqliteRow, prefix: &str) -> Result<Option<UserStatus>> {
    let status = UserStatus {
        emoji: row.try_get(format!("{prefix}status_emoji").as_str())?,
        text: row.try_get(format!("{prefix}status_text").as_str())?,
        until: row.try_get(format!("{prefix}status_until").as_str())?,
        busy: row.try_get(format!("{prefix}status_busy").as_str())?,
    };
    let empty = status.emoji.is_empty() && status.text.is_empty() && !status.busy;
    Ok((!empty).then_some(status))
}

pub(crate) fn role(s: &str) -> Result<Role> {
    Role::parse(s).ok_or_else(|| StoreError::Corrupt(format!("unknown role {s:?}")))
}

pub(crate) fn kind(s: &str) -> Result<ChannelKind> {
    ChannelKind::parse(s).ok_or_else(|| StoreError::Corrupt(format!("unknown channel kind {s:?}")))
}

pub(crate) fn opt_message_id(v: Option<i64>) -> Option<MessageId> {
    v.map(MessageId)
}

pub(crate) fn count(v: i64) -> u32 {
    u32::try_from(v.max(0)).unwrap_or(u32::MAX)
}
