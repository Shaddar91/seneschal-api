use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use uuid::Uuid;

use crate::errors::AppError;
use crate::middleware::auth::Claims;
use crate::models::change::{ChangeDetailResponse, ChangeResponse, ChangesListResponse};
use crate::AppState;

#[derive(Debug, Deserialize)]
struct ChangesQuery {
    limit: Option<i64>,
    cursor: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/changes", get(list_changes))
        .route("/api/changes/recent", get(recent_changes))
        .route("/api/changes/:id", get(get_change))
}

//parse cursor: "{epoch_millis}_{uuid}"
fn parse_cursor(cursor: &str) -> Option<(DateTime<Utc>, Uuid)> {
    let (millis_str, id_str) = cursor.split_once('_')?;
    let millis = millis_str.parse::<i64>().ok()?;
    let ts = DateTime::from_timestamp_millis(millis)?;
    let id = Uuid::parse_str(id_str).ok()?;
    Some((ts, id))
}

//build cursor from row data
fn make_cursor(detected_at: &DateTime<Utc>, id: &Uuid) -> String {
    format!("{}_{}", detected_at.timestamp_millis(), id)
}

//GET /api/changes — paginated, filtered by user subscriptions, cursor-based
async fn list_changes(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<ChangesQuery>,
) -> Result<Json<ChangesListResponse>, AppError> {
    let limit = params.limit.unwrap_or(20).clamp(1, 100);
    let cursor_data = params.cursor.as_deref().and_then(parse_cursor);
    let cursor_ts: Option<DateTime<Utc>> = cursor_data.map(|(ts, _)| ts);
    let cursor_id: Option<Uuid> = cursor_data.map(|(_, id)| id);

    let rows = sqlx::query_as::<_, ChangeResponse>(
        "SELECT rc.id, rc.title, rc.summary, rc.domain, rc.country, rc.severity, \
         rc.detected_at, rc.effective_date, rs.name as source_name \
         FROM regulatory_changes rc \
         LEFT JOIN regulatory_sources rs ON rc.source_id = rs.id \
         INNER JOIN user_subscriptions us \
           ON us.user_id = $1 AND us.country = rc.country AND us.domain = rc.domain \
         WHERE ($2::timestamptz IS NULL OR (rc.detected_at, rc.id) < ($2, $3::uuid)) \
         ORDER BY rc.detected_at DESC, rc.id DESC \
         LIMIT $4",
    )
    .bind(claims.user_id)
    .bind(cursor_ts)
    .bind(cursor_id)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;

    let has_more = rows.len() as i64 > limit;
    let changes: Vec<ChangeResponse> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if has_more {
        changes.last().map(|c| make_cursor(&c.detected_at, &c.id))
    } else {
        None
    };

    Ok(Json(ChangesListResponse {
        changes,
        has_more,
        next_cursor,
    }))
}

//GET /api/changes/:id — full detail
async fn get_change(
    State(state): State<AppState>,
    _claims: Claims,
    Path(id): Path<Uuid>,
) -> Result<Json<ChangeDetailResponse>, AppError> {
    let change = sqlx::query_as::<_, ChangeDetailResponse>(
        "SELECT rc.id, rc.title, rc.summary, rc.content_raw, rc.content_processed, \
         rc.domain, rc.country, rc.severity, rc.detected_at, rc.published_at, \
         rc.effective_date, rs.name as source_name, rc.metadata \
         FROM regulatory_changes rc \
         LEFT JOIN regulatory_sources rs ON rc.source_id = rs.id \
         WHERE rc.id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("change '{}' not found", id)))?;

    Ok(Json(change))
}

//GET /api/changes/recent — last 24h, filtered by subscriptions
async fn recent_changes(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<ChangeResponse>>, AppError> {
    let changes = sqlx::query_as::<_, ChangeResponse>(
        "SELECT rc.id, rc.title, rc.summary, rc.domain, rc.country, rc.severity, \
         rc.detected_at, rc.effective_date, rs.name as source_name \
         FROM regulatory_changes rc \
         LEFT JOIN regulatory_sources rs ON rc.source_id = rs.id \
         INNER JOIN user_subscriptions us \
           ON us.user_id = $1 AND us.country = rc.country AND us.domain = rc.domain \
         WHERE rc.detected_at >= NOW() - INTERVAL '24 hours' \
         ORDER BY rc.detected_at DESC",
    )
    .bind(claims.user_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(changes))
}
