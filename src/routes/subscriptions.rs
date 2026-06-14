use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::{Json, Router};
use uuid::Uuid;

use crate::errors::AppError;
use crate::middleware::auth::Claims;
use crate::models::subscription::{CreateSubscriptionRequest, SubscriptionResponse};
use crate::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/subscriptions", get(list_subscriptions).post(create_subscription))
        .route("/api/subscriptions/:id", delete(delete_subscription))
}

//GET /api/subscriptions — list user's subscriptions
async fn list_subscriptions(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<SubscriptionResponse>>, AppError> {
    let subs = sqlx::query_as::<_, SubscriptionResponse>(
        "SELECT id, country, domain, created_at \
         FROM user_subscriptions \
         WHERE user_id = $1 \
         ORDER BY created_at DESC",
    )
    .bind(claims.user_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(subs))
}

//POST /api/subscriptions — add subscription (country + domain)
async fn create_subscription(
    State(state): State<AppState>,
    claims: Claims,
    Json(req): Json<CreateSubscriptionRequest>,
) -> Result<(StatusCode, Json<SubscriptionResponse>), AppError> {
    if req.country.is_empty() || req.domain.is_empty() {
        return Err(AppError::BadRequest("country and domain are required".into()));
    }

    let sub = sqlx::query_as::<_, SubscriptionResponse>(
        "INSERT INTO user_subscriptions (user_id, country, domain) \
         VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, country, domain) DO NOTHING \
         RETURNING id, country, domain, created_at",
    )
    .bind(claims.user_id)
    .bind(&req.country)
    .bind(&req.domain)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Conflict("subscription already exists".into()))?;

    Ok((StatusCode::CREATED, Json(sub)))
}

//DELETE /api/subscriptions/:id — remove subscription
async fn delete_subscription(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let result = sqlx::query(
        "DELETE FROM user_subscriptions WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(claims.user_id)
    .execute(&state.pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("subscription not found".into()));
    }

    Ok(StatusCode::NO_CONTENT)
}
