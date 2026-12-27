use axum::{extract::State, http::{header, HeaderMap, StatusCode}, response::IntoResponse, routing::{get, post}, Json, Router};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

mod models;
mod service;

use models::{AppState, ScenarioRequest, Transaction};
use service::{analyze, import_csv, run_scenario};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"))).init();
    let state = AppState { transactions: Arc::new(RwLock::new(Vec::new())) };
    let app = Router::new()
        .route("/health", get(|| async { Json(serde_json::json!({"status":"ok","service":"researchos-financial-intelligence"})) }))
        .route("/api/v1/transactions", get(list_transactions).post(add_transaction))
        .route("/api/v1/import/csv", post(csv_import))
        .route("/api/v1/analysis/summary", get(summary))
        .route("/api/v1/scenarios", post(scenario))
        .with_state(state)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind server");
    tracing::info!(%addr, "ResearchOS API listening");
    axum::serve(listener, app).await.expect("server");
}

async fn list_transactions(State(state): State<AppState>) -> Json<Vec<Transaction>> {
    Json(state.transactions.read().await.clone())
}
async fn add_transaction(State(state): State<AppState>, Json(tx): Json<Transaction>) -> Result<Json<Transaction>, (StatusCode, String)> {
    if tx.merchant.trim().is_empty() || tx.currency.len() != 3 {
        return Err((StatusCode::BAD_REQUEST, "merchant is required and currency must be a 3-letter code".into()));
    }
    state.transactions.write().await.push(tx.clone());
    Ok(Json(tx))
}
async fn csv_import(State(state): State<AppState>, headers: HeaderMap, body: String) -> Result<impl IntoResponse, (StatusCode, String)> {
    let content_type = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    if !content_type.contains("text/csv") && !content_type.contains("application/octet-stream") {
        return Err((StatusCode::UNSUPPORTED_MEDIA_TYPE, "send CSV with Content-Type: text/csv".into()));
    }
    let parsed = import_csv(&body).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let count = parsed.len();
    state.transactions.write().await.extend(parsed);
    Ok((StatusCode::CREATED, Json(serde_json::json!({"imported":count,"status":"accepted"}))))
}
async fn summary(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(analyze(&state.transactions.read().await))
}
async fn scenario(Json(req): Json<ScenarioRequest>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    run_scenario(req).map(Json).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))
}
