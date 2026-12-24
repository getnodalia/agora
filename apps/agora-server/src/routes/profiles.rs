// SPDX-License-Identifier: MIT OR Apache-2.0
//! Profiles: name, line under the name, biography, colour, custom status and the two pictures.
//! They are metadata the server can read, shown only to people who share a workspace: for anyone
//! else a person answers "not found".

use agora_core::limits::{
    AVATAR_MAX_BYTES, AVATAR_MAX_SIDE, BANNER_MAX_BYTES, BANNER_MAX_HEIGHT, BANNER_MAX_WIDTH,
    PROFILE_COLORS,
};
use agora_core::{validate, UserId};
use agora_protocol::{
    Picture, Profile, ServerEvent, SetStatusRequest, UpdateProfileRequest, User, UserStatus,
};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderName};
use axum::Json;

use super::check_write;
use crate::auth::{now_ms, Auth};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// The larger of the two limits, for the routes' body limit.
pub(super) const PICTURE_MAX_BYTES: usize = BANNER_MAX_BYTES;

/// The caller as stored now, told to everyone who sees them.
async fn announce(state: &AppState, id: UserId) -> AppResult<User> {
    let user = state
        .store
        .user(id)
        .await?
        .ok_or_else(AppError::not_found)?;
    let mut audience = state.store.colleagues(id).await?;
    audience.push(id);
    state.hub.send(
        &audience,
        &ServerEvent::ProfileChanged { user: user.clone() },
    );
    Ok(user)
}

pub async fn update_me(
    State(state): State<AppState>,
    auth: Auth,
    Json(req): Json<UpdateProfileRequest>,
) -> AppResult<Json<User>> {
    let display_name = validate::display_name(&req.display_name)?;
    let title = req.title.as_deref().map(validate::title).transpose()?;
    let bio = req.bio.as_deref().map(validate::bio).transpose()?;
    if req.color.is_some_and(|c| c > PROFILE_COLORS) {
        return Err(AppError::invalid("that profile colour does not exist"));
    }
    check_write(&state, auth.user.id)?;
    state
        .store
        .update_profile(
            auth.user.id,
            &display_name,
            title.as_deref(),
            bio.as_deref(),
            req.color,
        )
        .await?;
    Ok(Json(announce(&state, auth.user.id).await?))
}

pub async fn set_status(
    State(state): State<AppState>,
    auth: Auth,
    Json(req): Json<SetStatusRequest>,
) -> AppResult<Json<User>> {
    let status = match req.status {
        Some(s) => UserStatus {
            emoji: validate::status_emoji(&s.emoji)?,
            text: validate::status_text(&s.text)?,
            until: s.until,
            busy: s.busy,
        },
        None => UserStatus::default(),
    };
    check_write(&state, auth.user.id)?;
    state.store.set_status(auth.user.id, &status).await?;
    Ok(Json(announce(&state, auth.user.id).await?))
}

/// Someone's profile. A person the caller shares nothing with does not exist for them.
pub async fn get(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<i64>,
) -> AppResult<Json<Profile>> {
    let id = UserId(id);
    if !state.store.sees_profile(auth.user.id, id).await? {
        return Err(AppError::not_found());
    }
    Ok(Json(
        state
            .store
            .profile(id)
            .await?
            .ok_or_else(AppError::not_found)?,
    ))
}

/// Check that `bytes` are a whole PNG or JPEG within the limits for `which`, by decoding them,
/// and say which. The media type the client claims is not trusted.
fn picture_type(which: Picture, bytes: &[u8]) -> Option<&'static str> {
    let (max_bytes, width, height) = match which {
        Picture::Avatar => (AVATAR_MAX_BYTES, AVATAR_MAX_SIDE, AVATAR_MAX_SIDE),
        Picture::Banner => (BANNER_MAX_BYTES, BANNER_MAX_WIDTH, BANNER_MAX_HEIGHT),
    };
    if bytes.is_empty() || bytes.len() > max_bytes {
        return None;
    }
    let mime = match image::guess_format(bytes).ok()? {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::Jpeg => "image/jpeg",
        _ => return None,
    };
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    (image.width() > 0 && image.height() > 0).then_some(mime)
}

async fn read(
    state: &AppState,
    auth: &Auth,
    id: i64,
    which: Picture,
) -> AppResult<([(HeaderName, String); 2], Vec<u8>)> {
    let id = UserId(id);
    if !state.store.sees_profile(auth.user.id, id).await? {
        return Err(AppError::not_found());
    }
    let (mime, data) = state
        .store
        .picture(id, which)
        .await?
        .ok_or_else(AppError::not_found)?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        ],
        data,
    ))
}

async fn write(
    state: &AppState,
    auth: &Auth,
    which: Picture,
    bytes: Option<Bytes>,
) -> AppResult<Json<User>> {
    check_write(state, auth.user.id)?;
    let id = auth.user.id;
    match bytes {
        Some(bytes) => {
            let checked = bytes.clone();
            let mime = tokio::task::spawn_blocking(move || picture_type(which, &checked))
                .await
                .ok()
                .flatten()
                .ok_or_else(|| {
                    AppError::invalid(match which {
                        Picture::Avatar => {
                            "the picture must be a PNG or JPEG of at most 512 × 512 pixels and 256 KiB"
                        }
                        Picture::Banner => {
                            "the banner must be a PNG or JPEG of at most 1500 × 600 pixels and 512 KiB"
                        }
                    })
                })?;
            state
                .store
                .set_picture(id, which, Some((mime, &bytes)), now_ms())
                .await?;
        }
        None => state.store.set_picture(id, which, None, 0).await?,
    }
    Ok(Json(announce(state, id).await?))
}

pub async fn get_avatar(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<i64>,
) -> AppResult<([(HeaderName, String); 2], Vec<u8>)> {
    read(&state, &auth, id, Picture::Avatar).await
}

pub async fn get_banner(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<i64>,
) -> AppResult<([(HeaderName, String); 2], Vec<u8>)> {
    read(&state, &auth, id, Picture::Banner).await
}

pub async fn put_avatar(
    State(state): State<AppState>,
    auth: Auth,
    bytes: Bytes,
) -> AppResult<Json<User>> {
    write(&state, &auth, Picture::Avatar, Some(bytes)).await
}

pub async fn put_banner(
    State(state): State<AppState>,
    auth: Auth,
    bytes: Bytes,
) -> AppResult<Json<User>> {
    write(&state, &auth, Picture::Banner, Some(bytes)).await
}

pub async fn delete_avatar(State(state): State<AppState>, auth: Auth) -> AppResult<Json<User>> {
    write(&state, &auth, Picture::Avatar, None).await
}

pub async fn delete_banner(State(state): State<AppState>, auth: Auth) -> AppResult<Json<User>> {
    write(&state, &auth, Picture::Banner, None).await
}
