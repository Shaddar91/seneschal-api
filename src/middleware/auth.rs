use async_trait::async_trait;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use uuid::Uuid;

use crate::errors::AppError;
use crate::services::auth::validate_access_token;
use crate::AppState;

#[derive(Debug, Clone)]
pub struct Claims {
    pub user_id: Uuid,
    pub role: String,
}

#[async_trait]
impl FromRequestParts<AppState> for Claims {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("MISSING_AUTH".into()))?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or_else(|| AppError::Unauthorized("INVALID_AUTH".into()))?;

        let jwt_claims = validate_access_token(token, &state.jwt_secret)?;

        let user_id = Uuid::parse_str(&jwt_claims.sub)
            .map_err(|_| AppError::Unauthorized("INVALID_TOKEN".into()))?;

        Ok(Claims {
            user_id,
            role: jwt_claims.role,
        })
    }
}
