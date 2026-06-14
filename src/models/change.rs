use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

//full database row
#[derive(Debug, Serialize, FromRow)]
pub struct RegulatoryChange {
    pub id: Uuid,
    pub source_id: Option<Uuid>,
    pub title: String,
    pub summary: Option<String>,
    pub content_raw: Option<String>,
    pub content_processed: Option<String>,
    pub domain: String,
    pub country: String,
    pub effective_date: Option<NaiveDate>,
    pub detected_at: DateTime<Utc>,
    pub published_at: Option<DateTime<Utc>>,
    pub severity: String,
    pub metadata: Option<serde_json::Value>,
}

//list view — excludes content_raw for lighter payloads
#[derive(Debug, Serialize, FromRow)]
pub struct ChangeResponse {
    pub id: Uuid,
    pub title: String,
    pub summary: Option<String>,
    pub domain: String,
    pub country: String,
    pub severity: String,
    pub detected_at: DateTime<Utc>,
    pub effective_date: Option<NaiveDate>,
    pub source_name: Option<String>,
}

//full detail view with all fields
#[derive(Debug, Serialize, FromRow)]
pub struct ChangeDetailResponse {
    pub id: Uuid,
    pub title: String,
    pub summary: Option<String>,
    pub content_raw: Option<String>,
    pub content_processed: Option<String>,
    pub domain: String,
    pub country: String,
    pub severity: String,
    pub detected_at: DateTime<Utc>,
    pub published_at: Option<DateTime<Utc>>,
    pub effective_date: Option<NaiveDate>,
    pub source_name: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

//paginated list wrapper
#[derive(Debug, Serialize)]
pub struct ChangesListResponse {
    pub changes: Vec<ChangeResponse>,
    pub has_more: bool,
    pub next_cursor: Option<String>,
}
