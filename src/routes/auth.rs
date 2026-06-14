use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};

use crate::errors::AppError;
use crate::middleware::auth::Claims;
use crate::models::user::{
    AuthResponse, LoginRequest, RefreshRequest, RegisterRequest, User, UserPublic,
};
use crate::services::auth;
use crate::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/auth/register", post(register))
        .route("/api/auth/login", post(login))
        .route("/api/auth/refresh", post(refresh))
        .route("/api/auth/logout", post(logout))
}

async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), AppError> {
    //validate inputs
    auth::validate_email(&req.email)?;
    auth::validate_password(&req.password)?;

    //check email uniqueness
    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE email = $1")
        .bind(&req.email)
        .fetch_one(&state.pool)
        .await?;
    if existing.0 > 0 {
        return Err(AppError::Conflict("email already registered".into()));
    }

    //hash password
    let password_hash = auth::hash_password(&req.password)?;

    //insert user
    let user = sqlx::query_as::<_, UserPublic>(
        "INSERT INTO users (email, password_hash, display_name, jurisdiction) \
         VALUES ($1, $2, $3, $4) \
         RETURNING id, email, display_name, role, jurisdiction, preferred_language",
    )
    .bind(&req.email)
    .bind(&password_hash)
    .bind(&req.display_name)
    .bind(&req.jurisdiction)
    .fetch_one(&state.pool)
    .await?;

    //create tokens
    let access_token = auth::create_access_token(
        user.id,
        &user.role,
        &state.jwt_secret,
        state.jwt_access_expiry_secs,
    )?;
    let refresh_token = auth::create_refresh_token();
    let refresh_hash = auth::hash_refresh_token(&refresh_token);

    //store session
    let expires_at =
        chrono::Utc::now() + chrono::Duration::seconds(state.jwt_refresh_expiry_secs);
    sqlx::query(
        "INSERT INTO user_sessions (user_id, refresh_token_hash, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(user.id)
    .bind(&refresh_hash)
    .bind(expires_at)
    .execute(&state.pool)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            access_token,
            refresh_token,
            user,
        }),
    ))
}

async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    //find user by email
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = $1")
        .bind(&req.email)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::Unauthorized("Invalid credentials".into()))?;

    //verify password — same error for wrong email and wrong password
    if !auth::verify_password(&req.password, &user.password_hash)? {
        return Err(AppError::Unauthorized("Invalid credentials".into()));
    }

    //create tokens
    let access_token = auth::create_access_token(
        user.id,
        &user.role,
        &state.jwt_secret,
        state.jwt_access_expiry_secs,
    )?;
    let refresh_token = auth::create_refresh_token();
    let refresh_hash = auth::hash_refresh_token(&refresh_token);

    //store session
    let expires_at =
        chrono::Utc::now() + chrono::Duration::seconds(state.jwt_refresh_expiry_secs);
    sqlx::query(
        "INSERT INTO user_sessions (user_id, refresh_token_hash, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(user.id)
    .bind(&refresh_hash)
    .bind(expires_at)
    .execute(&state.pool)
    .await?;

    let user_public = UserPublic {
        id: user.id,
        email: user.email,
        display_name: user.display_name,
        role: user.role,
        jurisdiction: user.jurisdiction,
        preferred_language: user.preferred_language,
    };

    Ok(Json(AuthResponse {
        access_token,
        refresh_token,
        user: user_public,
    }))
}

async fn refresh(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    let refresh_hash = auth::hash_refresh_token(&req.refresh_token);

    //look up session
    let session: (uuid::Uuid, uuid::Uuid, chrono::DateTime<chrono::Utc>) = sqlx::query_as(
        "SELECT id, user_id, expires_at FROM user_sessions WHERE refresh_token_hash = $1",
    )
    .bind(&refresh_hash)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Unauthorized("invalid refresh token".into()))?;

    let (session_id, user_id, expires_at) = session;

    //check expiry
    if expires_at < chrono::Utc::now() {
        sqlx::query("DELETE FROM user_sessions WHERE id = $1")
            .bind(session_id)
            .execute(&state.pool)
            .await?;
        return Err(AppError::Unauthorized("refresh token expired".into()));
    }

    //delete old session
    sqlx::query("DELETE FROM user_sessions WHERE id = $1")
        .bind(session_id)
        .execute(&state.pool)
        .await?;

    //get user
    let user = sqlx::query_as::<_, UserPublic>(
        "SELECT id, email, display_name, role, jurisdiction, preferred_language \
         FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.pool)
    .await?;

    //create new tokens
    let access_token = auth::create_access_token(
        user.id,
        &user.role,
        &state.jwt_secret,
        state.jwt_access_expiry_secs,
    )?;
    let new_refresh_token = auth::create_refresh_token();
    let new_refresh_hash = auth::hash_refresh_token(&new_refresh_token);

    //store new session
    let new_expires_at =
        chrono::Utc::now() + chrono::Duration::seconds(state.jwt_refresh_expiry_secs);
    sqlx::query(
        "INSERT INTO user_sessions (user_id, refresh_token_hash, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(user.id)
    .bind(&new_refresh_hash)
    .bind(new_expires_at)
    .execute(&state.pool)
    .await?;

    Ok(Json(AuthResponse {
        access_token,
        refresh_token: new_refresh_token,
        user,
    }))
}

async fn logout(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<serde_json::Value>, AppError> {
    //delete all sessions for user
    sqlx::query("DELETE FROM user_sessions WHERE user_id = $1")
        .bind(claims.user_id)
        .execute(&state.pool)
        .await?;

    Ok(Json(serde_json::json!({ "message": "logged out" })))
}
