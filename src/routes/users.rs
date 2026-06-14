use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::errors::AppError;
use crate::middleware::auth::Claims;
use crate::models::user::{UpdateUserRequest, UserPublic};
use crate::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/users/me", get(get_me).patch(update_me))
}

async fn get_me(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<UserPublic>, AppError> {
    let user = sqlx::query_as::<_, UserPublic>(
        "SELECT id, email, display_name, role, jurisdiction, preferred_language \
         FROM users WHERE id = $1",
    )
    .bind(claims.user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("user not found".into()))?;

    Ok(Json(user))
}

async fn update_me(
    State(state): State<AppState>,
    claims: Claims,
    Json(req): Json<UpdateUserRequest>,
) -> Result<Json<UserPublic>, AppError> {
    let user = sqlx::query_as::<_, UserPublic>(
        "UPDATE users SET \
            display_name = COALESCE($2, display_name), \
            jurisdiction = COALESCE($3, jurisdiction), \
            preferred_language = COALESCE($4, preferred_language), \
            notification_preferences = COALESCE($5, notification_preferences), \
            updated_at = NOW() \
         WHERE id = $1 \
         RETURNING id, email, display_name, role, jurisdiction, preferred_language",
    )
    .bind(claims.user_id)
    .bind(&req.display_name)
    .bind(&req.jurisdiction)
    .bind(&req.preferred_language)
    .bind(&req.notification_preferences)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(user))
}
