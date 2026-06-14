use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::errors::AppError;
use crate::middleware::auth::Claims;
use crate::AppState;

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: String,
    limit: Option<u32>,
}

#[derive(Debug, Serialize)]
struct SearchResult {
    id: String,
    text: String,
    score: f64,
    metadata: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct SearchResponse {
    results: Vec<SearchResult>,
    query: String,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/search", get(semantic_search))
}

//GET /api/search?q=...&limit=10 — semantic search via OpenViking, behind ai_summaries flag
async fn semantic_search(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<SearchQuery>,
) -> Result<Json<SearchResponse>, AppError> {
    //gate behind ai_summaries feature flag
    state.flag_service.require("ai_summaries", &claims.role)?;

    let q = params.q.trim();
    if q.is_empty() {
        return Err(AppError::BadRequest("query parameter 'q' is required".into()));
    }

    let limit = params.limit.unwrap_or(10).clamp(1, 50);

    //call OpenViking query endpoint
    let ov_url = format!("{}/v1/query", state.openviking_url);
    let ov_payload = serde_json::json!({
        "collection": "seneschal-changes",
        "query": q,
        "n_results": limit,
    });

    let client = reqwest::Client::new();
    let ov_resp = client
        .post(&ov_url)
        .json(&ov_payload)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("openviking request failed: {}", e)))?;

    if !ov_resp.status().is_success() {
        let status = ov_resp.status().as_u16();
        let body = ov_resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "openviking returned {}: {}",
            status,
            &body[..body.len().min(200)]
        )));
    }

    let ov_body: serde_json::Value = ov_resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("openviking response parse error: {}", e)))?;

    //parse OpenViking response into our format
    let results = parse_ov_results(&ov_body);

    Ok(Json(SearchResponse {
        results,
        query: q.to_string(),
    }))
}

fn parse_ov_results(body: &serde_json::Value) -> Vec<SearchResult> {
    //openviking returns {"results": [{"id": ..., "text": ..., "score": ..., "metadata": ...}]}
    let empty = vec![];
    let items = body.get("results").and_then(|r| r.as_array()).unwrap_or(&empty);

    items
        .iter()
        .filter_map(|item| {
            Some(SearchResult {
                id: item.get("id")?.as_str()?.to_string(),
                text: item.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string(),
                score: item.get("score").and_then(|s| s.as_f64()).unwrap_or(0.0),
                metadata: item.get("metadata").cloned().unwrap_or(serde_json::Value::Null),
            })
        })
        .collect()
}
