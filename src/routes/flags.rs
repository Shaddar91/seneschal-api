use axum::extract::{Path, State};
use axum::routing::{get, patch};
use axum::{Json, Router};

use crate::errors::AppError;
use crate::middleware::auth::Claims;
use crate::models::flag::{FeatureFlag, FlagResponse, UpdateFlagRequest};
use crate::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/flags", get(get_flags))
        .route("/api/admin/flags", get(admin_get_flags))
        .route("/api/admin/flags/:name", patch(admin_update_flag))
}

//GET /api/flags — returns flags for current user's role
async fn get_flags(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<FlagResponse>>, AppError> {
    let flags = state.flag_service.get_flags_for_role(&claims.role);
    Ok(Json(flags))
}

//GET /api/admin/flags — admin only, returns all flags with full details
async fn admin_get_flags(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<FeatureFlag>>, AppError> {
    if claims.role != "admin" {
        return Err(AppError::Forbidden("admin access required".into()));
    }

    let flags = sqlx::query_as::<_, FeatureFlag>(
        "SELECT id, name, description, enabled, required_role, metadata, created_at, updated_at \
         FROM feature_flags ORDER BY name",
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(flags))
}

//PATCH /api/admin/flags/:name — toggle enabled or change required_role
async fn admin_update_flag(
    State(state): State<AppState>,
    claims: Claims,
    Path(name): Path<String>,
    Json(req): Json<UpdateFlagRequest>,
) -> Result<Json<FeatureFlag>, AppError> {
    if claims.role != "admin" {
        return Err(AppError::Forbidden("admin access required".into()));
    }

    let flag = sqlx::query_as::<_, FeatureFlag>(
        "UPDATE feature_flags SET \
            enabled = COALESCE($2, enabled), \
            required_role = COALESCE($3, required_role), \
            updated_at = NOW() \
         WHERE name = $1 \
         RETURNING id, name, description, enabled, required_role, metadata, created_at, updated_at",
    )
    .bind(&name)
    .bind(req.enabled)
    .bind(&req.required_role)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("flag '{}' not found", name)))?;

    Ok(Json(flag))
}
