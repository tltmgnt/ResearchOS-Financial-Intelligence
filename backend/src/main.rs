mod finance;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Query, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use finance::{MAX_ROWS, Transaction, analyze, parse_csv};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row, postgres::PgPoolOptions};
use std::{collections::HashMap, net::SocketAddr};
use tower_http::set_header::SetResponseHeaderLayer;

type ApiResult<T> = Result<T, (StatusCode, String)>;

fn internal(error: impl std::fmt::Display) -> (StatusCode, String) {
    eprintln!("database error: {error}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Internal server error".into(),
    )
}

async fn local_only(request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let hostname = host.split(':').next().unwrap_or("");
    let origin_ok = request.headers().get(header::ORIGIN).is_none_or(|origin| {
        origin.to_str().is_ok_and(|origin| {
            origin == format!("http://{host}") || origin == format!("https://{host}")
        })
    });
    if !matches!(hostname, "localhost" | "127.0.0.1") || !origin_ok {
        return (
            StatusCode::FORBIDDEN,
            "Only same-origin localhost requests are allowed",
        )
            .into_response();
    }
    next.run(request).await
}

async fn rows(pool: &PgPool) -> ApiResult<Vec<Transaction>> {
    let rows = sqlx::query("SELECT date, description, amount_cents, category, import_id FROM transactions ORDER BY date, id")
        .fetch_all(pool).await.map_err(internal)?;
    Ok(rows
        .into_iter()
        .map(|r| Transaction {
            date: r.get::<NaiveDate, _>("date"),
            description: r.get("description"),
            amount_cents: r.get("amount_cents"),
            category: r.get("category"),
            import_id: r.get("import_id"),
        })
        .collect())
}

async fn transactions(State(pool): State<PgPool>) -> ApiResult<Json<Vec<Transaction>>> {
    Ok(Json(rows(&pool).await?))
}

#[derive(Serialize)]
struct Import {
    id: i64,
    sha256: String,
    imported_at: DateTime<Utc>,
    row_count: i32,
}

async fn imports(State(pool): State<PgPool>) -> ApiResult<Json<Vec<Import>>> {
    let rows =
        sqlx::query("SELECT id, sha256, imported_at, row_count FROM imports ORDER BY id DESC")
            .fetch_all(&pool)
            .await
            .map_err(internal)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| Import {
                id: r.get("id"),
                sha256: r.get("sha256"),
                imported_at: r.get("imported_at"),
                row_count: r.get("row_count"),
            })
            .collect(),
    ))
}

async fn import_csv(
    State(pool): State<PgPool>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> ApiResult<(StatusCode, Json<Import>)> {
    if headers
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.split(';').next())
        != Some("text/csv")
    {
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Content-Type must be text/csv".into(),
        ));
    }
    let transactions = parse_csv(&body).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let hash = format!("{:x}", Sha256::digest(&body));
    let mut tx = pool.begin().await.map_err(internal)?;
    sqlx::query("SELECT pg_advisory_xact_lock(72636701)")
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;
    if count + transactions.len() as i64 > MAX_ROWS as i64 {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("database limit is {MAX_ROWS} transactions"),
        ));
    }
    let existing: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM imports WHERE sha256 = $1)")
            .bind(&hash)
            .fetch_one(&mut *tx)
            .await
            .map_err(internal)?;
    if existing {
        return Err((
            StatusCode::CONFLICT,
            "This exact file was already imported".into(),
        ));
    }
    let row = sqlx::query(
        "INSERT INTO imports (sha256, row_count) VALUES ($1, $2) RETURNING id, imported_at",
    )
    .bind(&hash)
    .bind(transactions.len() as i32)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;
    let id: i64 = row.get("id");
    for item in &transactions {
        sqlx::query("INSERT INTO transactions (import_id, date, description, amount_cents, category) VALUES ($1, $2, $3, $4, $5)")
            .bind(id).bind(item.date).bind(&item.description).bind(item.amount_cents).bind(&item.category)
            .execute(&mut *tx).await.map_err(internal)?;
    }
    tx.commit().await.map_err(internal)?;
    Ok((
        StatusCode::CREATED,
        Json(Import {
            id,
            sha256: hash,
            imported_at: row.get("imported_at"),
            row_count: transactions.len() as i32,
        }),
    ))
}

async fn report(
    State(pool): State<PgPool>,
    Query(params): Query<HashMap<String, String>>,
) -> ApiResult<Json<finance::Analysis>> {
    let opening = params
        .get("opening_cents")
        .map_or(Ok(0), |value| value.parse::<i64>())
        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid opening balance".into()))?;
    if opening.unsigned_abs() > 10_000_000_000 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Opening balance is too large".into(),
        ));
    }
    Ok(Json(analyze(&rows(&pool).await?, opening)))
}

#[derive(Deserialize)]
struct Scenario {
    income_change_percent: i32,
    expense_change_percent: i32,
}

#[derive(Serialize)]
struct ScenarioResult {
    income_cents: i64,
    expenses_cents: i64,
    net_cents: i64,
    gap_cents: i64,
}

async fn scenario(
    State(pool): State<PgPool>,
    Json(input): Json<Scenario>,
) -> ApiResult<Json<ScenarioResult>> {
    if !(-100..=100).contains(&input.income_change_percent)
        || !(-100..=100).contains(&input.expense_change_percent)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Changes must be between -100 and 100 percent".into(),
        ));
    }
    let report = analyze(&rows(&pool).await?, 0);
    let income = report.income_cents * i64::from(100 + input.income_change_percent) / 100;
    let expenses = report.expenses_cents * i64::from(100 + input.expense_change_percent) / 100;
    Ok(Json(ScenarioResult {
        income_cents: income,
        expenses_cents: expenses,
        net_cents: income - expenses,
        gap_cents: (expenses - income).max(0),
    }))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL is required");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS imports (id BIGSERIAL PRIMARY KEY, sha256 TEXT NOT NULL UNIQUE, imported_at TIMESTAMPTZ NOT NULL DEFAULT now(), row_count INTEGER NOT NULL)")
        .execute(&pool).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS transactions (id BIGSERIAL PRIMARY KEY, import_id BIGINT NOT NULL REFERENCES imports(id), date DATE NOT NULL, description TEXT NOT NULL, amount_cents BIGINT NOT NULL, category TEXT NOT NULL)")
        .execute(&pool).await?;
    let app = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/transactions", get(transactions))
        .route("/api/imports", get(imports).post(import_csv))
        .route("/api/analysis", get(report))
        .route("/api/scenario", post(scenario))
        .with_state(pool)
        .layer(DefaultBodyLimit::max(1_048_576))
        .layer(middleware::from_fn(local_only))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ));
    let addr: SocketAddr = std::env::var("LISTEN_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("ResearchOS API listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
