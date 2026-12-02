use std::net::SocketAddr;

use agora_core::validate;
use agora_protocol::{
    ErrorCode, LoginRequest, RegisterRequest, RevokeOtherSessionsRequest, ServerInfo,
    SessionResponse, UpdateProfileRequest, User,
};
use agora_storage::StoreError;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;

use super::client_ip;
use crate::auth::{self, now_ms, Auth};
use crate::config::RegistrationPolicy;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

pub async fn server_info(State(state): State<AppState>) -> Json<ServerInfo> {
    Json(ServerInfo {
        name: state.config.name.clone(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        api_version: agora_protocol::API_VERSION,
        registration: state.config.registration.into(),
    })
}

fn check_auth_rate(state: &AppState, peer: SocketAddr, headers: &HeaderMap) -> AppResult<()> {
    let ip = client_ip(state, peer, headers);
    if state
        .limiter
        .allow(&format!("auth:{ip}"), state.config.limits.auth_per_minute)
    {
        Ok(())
    } else {
        Err(AppError::rate_limited())
    }
}

pub(super) async fn new_session(state: &AppState, user: User) -> AppResult<SessionResponse> {
    let token = auth::random_token(32);
    let now = now_ms();
    let expires_at = now.saturating_add(i64::from(state.config.session_days) * 86_400_000);
    state
        .store
        .create_session(&auth::token_hash(&token), user.id, now, expires_at)
        .await?;
    Ok(SessionResponse {
        token,
        expires_at,
        user,
    })
}

pub async fn register(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> AppResult<(StatusCode, Json<SessionResponse>)> {
    check_auth_rate(&state, peer, &headers)?;
    let username = validate::username(&req.username)?;
    let display_name = validate::display_name(&req.display_name)?;
    validate::password(&req.password)?;
    let invite = req
        .invite_code
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());

    let first = state.store.user_count().await? == 0;
    let allowed = if first {
        invite.is_some()
    } else {
        match state.config.registration {
            RegistrationPolicy::Open => true,
            RegistrationPolicy::InviteOnly => invite.is_some(),
            RegistrationPolicy::Closed => false,
        }
    };
    if !allowed {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            ErrorCode::RegistrationClosed,
            "this server only accepts new accounts with an invitation",
        ));
    }
    let invite_hash = invite.map(auth::token_hash);
    let hash = auth::hash_password(req.password).await?;
    let created = if first {
        // Every path rechecks initialization under a SQLite write lock after hashing.
        let token_hash = invite_hash.as_deref().ok_or_else(|| {
            AppError::new(
                StatusCode::FORBIDDEN,
                ErrorCode::RegistrationClosed,
                "a server initialization token is required",
            )
        })?;
        state
            .store
            .initialize_user(&username, &display_name, &hash, token_hash, now_ms())
            .await
            .map(|user| (user, None))
    } else if let Some(invite_hash) = &invite_hash {
        state
            .store
            .create_invited_user(&username, &display_name, &hash, invite_hash, now_ms())
            .await
            .map(|(user, joined)| (user, Some(joined)))
    } else {
        state
            .store
            .create_user(&username, &display_name, &hash, now_ms())
            .await
            .map(|user| (user, None))
    };
    let (user, joined) = match created {
        Ok(result) => result,
        Err(StoreError::Conflict) => {
            let mut e = AppError::conflict("that username is taken");
            e.body.field = Some("username".into());
            return Err(e);
        }
        Err(e) => return Err(e.into()),
    };
    if let Some(joined) = joined {
        // Notification failure must not report that a committed registration failed.
        if let Err(e) = super::workspaces::notify_joined(&state, &user, joined).await {
            tracing::warn!(status = %e.status, "could not notify workspace of registration");
        }
    }
    tracing::info!(user = %user.id, "account created");
    Ok((StatusCode::CREATED, Json(new_session(&state, user).await?)))
}

pub async fn login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> AppResult<Json<SessionResponse>> {
    check_auth_rate(&state, peer, &headers)?;
    let wrong = || {
        AppError::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthenticated,
            "wrong username or password",
        )
    };
    if req.password.chars().count() > agora_core::limits::PASSWORD_MAX {
        return Err(wrong());
    }
    let username = req.username.trim().to_lowercase();
    let found = state.store.user_credentials(&username).await?;
    let hash = found
        .as_ref()
        .map_or_else(|| state.dummy_hash.to_string(), |(_, h)| h.clone());
    let ok = auth::verify_password(req.password, hash).await;
    let user = match found {
        Some((user, _)) if ok => user,
        _ => return Err(wrong()),
    };
    if !state.store.has_totp(user.id).await? {
        return Ok(Json(new_session(&state, user).await?));
    }
    let totp = req.totp.as_deref().map(crate::mfa_crypto::normalize_code);
    let recovery = req
        .recovery_code
        .as_deref()
        .map(crate::mfa_crypto::normalize_code);
    if totp.as_deref().is_none_or(str::is_empty) && recovery.as_deref().is_none_or(str::is_empty) {
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::MfaRequired,
            "enter the code from your authenticator app",
        ));
    }
    // Codes are guessable in a way passwords are not: limit them per account as well.
    if !state.limiter.allow(
        &format!("mfa:{}", user.id),
        state.config.limits.auth_per_minute.min(5),
    ) {
        return Err(AppError::rate_limited());
    }
    let token = auth::random_token(32);
    let now = now_ms();
    let expires_at = now.saturating_add(i64::from(state.config.session_days) * 86_400_000);
    let hash = auth::token_hash(&token);
    let created = match (totp.filter(|c| !c.is_empty()), recovery) {
        (Some(code), _) => {
            crate::mfa_service::verify_totp_and_create_session(
                &state.store,
                &state.mfa.key,
                user.id,
                &code,
                &hash,
                now,
                expires_at,
            )
            .await
        }
        (None, Some(code)) => {
            crate::mfa_service::verify_recovery_and_create_session(
                &state.store,
                user.id,
                &code,
                &hash,
                now,
                expires_at,
            )
            .await
        }
        (None, None) => Ok(None),
    }
    .map_err(|e| {
        tracing::error!(error = %e, "two-step sign-in failed");
        AppError::internal()
    })?;
    if created.is_none() {
        let mut e = AppError::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::MfaRequired,
            "that code is not valid",
        );
        e.body.field = Some("code".into());
        return Err(e);
    }
    Ok(Json(SessionResponse {
        token,
        expires_at,
        user,
    }))
}

pub async fn logout(State(state): State<AppState>, auth: Auth) -> AppResult<StatusCode> {
    if let Some(id) = state.store.delete_session(&auth.token_hash).await? {
        state.hub.close_session(id);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Require the account password again before revoking other sessions.
pub async fn revoke_other_sessions(
    State(state): State<AppState>,
    auth: Auth,
    Json(req): Json<RevokeOtherSessionsRequest>,
) -> AppResult<StatusCode> {
    if !state.limiter.allow(
        &format!("reauth:{}", auth.user.id),
        state.config.limits.auth_per_minute,
    ) {
        return Err(AppError::rate_limited());
    }
    let wrong = || {
        AppError::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthenticated,
            "authentication failed",
        )
    };
    if req.password.chars().count() > agora_core::limits::PASSWORD_MAX {
        return Err(wrong());
    }
    let (_, hash) = state
        .store
        .user_credentials(&auth.user.username)
        .await?
        .ok_or_else(wrong)?;
    if !auth::verify_password(req.password, hash).await {
        return Err(wrong());
    }
    let ids = state
        .store
        .delete_other_sessions(auth.user.id, auth.session_id)
        .await?;
    for id in &ids {
        state.hub.close_session(*id);
    }
    tracing::info!(user = %auth.user.id, count = ids.len(), "other sessions revoked");
    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(auth: Auth) -> Json<User> {
    Json(auth.user)
}

pub async fn update_me(
    State(state): State<AppState>,
    auth: Auth,
    Json(req): Json<UpdateProfileRequest>,
) -> AppResult<Json<User>> {
    let display_name = validate::display_name(&req.display_name)?;
    state
        .store
        .set_display_name(auth.user.id, &display_name)
        .await?;
    Ok(Json(User {
        display_name,
        ..auth.user
    }))
}

/// `POST /me/delete`: delete the caller's account after the password and the username are typed
/// again. A person who owns a workspace or an organization must hand it over or delete it
/// first, since nobody else could run it.
pub async fn delete_me(
    State(state): State<AppState>,
    auth: Auth,
    Json(req): Json<agora_protocol::DeleteAccountRequest>,
) -> AppResult<StatusCode> {
    if !state.limiter.allow(
        &format!("reauth:{}", auth.user.id),
        state.config.limits.auth_per_minute,
    ) {
        return Err(AppError::rate_limited());
    }
    let wrong = || {
        AppError::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthenticated,
            "authentication failed",
        )
    };
    if req.password.chars().count() > agora_core::limits::PASSWORD_MAX {
        return Err(wrong());
    }
    let (_, hash) = state
        .store
        .user_credentials(&auth.user.username)
        .await?
        .ok_or_else(wrong)?;
    if !auth::verify_password(req.password, hash).await {
        return Err(wrong());
    }
    if req.username.trim() != auth.user.username {
        return Err(AppError::invalid(
            "type your username exactly to confirm deleting the account",
        ));
    }
    let workspaces = state.store.workspaces_of(auth.user.id).await?;
    for w in workspaces
        .iter()
        .filter(|w| w.role == agora_core::Role::Owner)
    {
        if state.store.owner_count(w.id).await? <= 1 {
            return Err(AppError::forbidden(
                "you own a workspace: make someone else an owner, or delete the workspace, first",
            ));
        }
    }
    if state
        .store
        .organizations_of(auth.user.id)
        .await?
        .iter()
        .any(|o| o.role == agora_core::Role::Owner)
    {
        return Err(AppError::forbidden(
            "you own an organization: it has to be handled before the account can go",
        ));
    }
    let mut audience = Vec::new();
    for w in &workspaces {
        audience.extend(state.store.workspace_member_ids(w.id).await?);
    }
    let sessions = state.store.delete_account(auth.user.id).await?;
    for id in sessions {
        state.hub.close_session(id);
    }
    for w in &workspaces {
        state.hub.send(
            &audience,
            &agora_protocol::ServerEvent::WorkspaceChanged { workspace_id: w.id },
        );
    }
    tracing::info!(user = %auth.user.id, "account deleted");
    Ok(StatusCode::NO_CONTENT)
}
