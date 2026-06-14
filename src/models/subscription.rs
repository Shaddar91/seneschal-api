use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct UserSubscription {
    pub id: Uuid,
    pub user_id: Uuid,
    pub country: String,
    pub domain: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSubscriptionRequest {
    pub country: String,
    pub domain: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SubscriptionResponse {
    pub id: Uuid,
    pub country: String,
    pub domain: String,
    pub created_at: DateTime<Utc>,
}
