//! sanctifier-api: hosted Sanctifier service (issue #2251).
//!
//! Routes
//!   GET  /health         liveness + readiness (Railway healthcheck)
//!   POST /v1/analyze     {"source": "..."} -> same report as the in-browser scanner
//!   POST /v1/telemetry   opt-in anonymous usage event from the CLI / Action / VS Code
//!   GET  /v1/stats       public aggregates for the /stats page
//!
//! Env
//!   DATABASE_URL       Postgres (required in production; without it telemetry/stats return 503)
//!   TELEMETRY_SALT     secret mixed into the daily caller hash (required with DATABASE_URL)
//!   API_KEYS           optional comma-separated keys for a higher analyze limit
//!   ANON_ANALYZE_PER_MIN / KEY_ANALYZE_PER_MIN / TELEMETRY_PER_MIN   rate limits
//!   CLIENT_IP_HEADER   header carrying the real client IP behind the proxy (default x-real-ip)
//!   CORS_ORIGINS       comma-separated browser origins allowed to call the API
//!   PORT               listen port (Railway sets it)

mod engine;
mod limits;
mod stats;
mod telemetry;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, DefaultBodyLimit, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use sqlx::postgres::{PgPool, PgPoolOptions};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use engine::{Engine, EngineError, MAX_SOURCE_BYTES};
use limits::{caller_hash, RateLimiter};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const STUCK_LIMIT: usize = 4;

pub struct AppState {
    engine: Engine,
    db: Option<PgPool>,
    salt: String,
    api_keys: Vec<String>,
    ip_header: String,
    analyze_anon: RateLimiter,
    analyze_keyed: RateLimiter,
    telemetry_limit: RateLimiter,
}

type Shared = Arc<AppState>;

fn env_num(name: &str, default: u32) -> u32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let db = match std::env::var("DATABASE_URL") {
        Ok(url) if !url.is_empty() => {
            let pool = PgPoolOptions::new()
                .max_connections(5)
                .acquire_timeout(Duration::from_secs(5))
                .connect(&url)
                .await?;
            sqlx::migrate!("./migrations").run(&pool).await?;
            Some(pool)
        }
        _ => {
            tracing::warn!("DATABASE_URL not set: telemetry and stats are disabled");
            None
        }
    };
    let salt = std::env::var("TELEMETRY_SALT").unwrap_or_default();
    if db.is_some() && salt.len() < 32 {
        anyhow::bail!("TELEMETRY_SALT must be at least 32 characters when DATABASE_URL is set");
    }

    let state = Arc::new(AppState {
        engine: Engine::new(
            env_num("MAX_CONCURRENT_SCANS", 4) as usize,
            Duration::from_secs(10),
        ),
        db,
        salt,
        api_keys: std::env::var("API_KEYS")
            .unwrap_or_default()
            .split(',')
            .map(|k| k.trim().to_string())
            .filter(|k| k.len() >= 24)
            .collect(),
        ip_header: std::env::var("CLIENT_IP_HEADER").unwrap_or_else(|_| "x-real-ip".into()),
        analyze_anon: RateLimiter::per_minute(env_num("ANON_ANALYZE_PER_MIN", 10)),
        analyze_keyed: RateLimiter::per_minute(env_num("KEY_ANALYZE_PER_MIN", 120)),
        telemetry_limit: RateLimiter::per_minute(env_num("TELEMETRY_PER_MIN", 60)),
    });

    if let Some(db) = state.db.clone() {
        tokio::spawn(stats::retention_task(db));
    }

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!(%addr, version = VERSION, "sanctifier-api listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}

pub fn app(state: Shared) -> Router {
    let origins: Vec<HeaderValue> = std::env::var("CORS_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|o| HeaderValue::from_str(o.trim()).ok())
        .filter(|o| !o.is_empty())
        .collect();
    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
        ])
        .allow_origin(origins);

    Router::new()
        .route("/health", get(health))
        .route("/v1/analyze", post(analyze))
        .route("/v1/telemetry", post(telemetry_in))
        .route("/v1/stats", get(stats_out))
        // +4 KB for the JSON envelope around the source.
        .layer(DefaultBodyLimit::max(MAX_SOURCE_BYTES + 4096))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn client_ip(state: &AppState, headers: &HeaderMap, peer: SocketAddr) -> String {
    headers
        .get(state.ip_header.as_str())
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(',').next().unwrap_or("").trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| peer.ip().to_string())
}

fn api_key_ok(state: &AppState, headers: &HeaderMap) -> Option<bool> {
    let given = headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?;
    use subtle::ConstantTimeEq;
    Some(
        state
            .api_keys
            .iter()
            .any(|k| k.as_bytes().ct_eq(given.as_bytes()).into()),
    )
}

fn err(status: StatusCode, code: &str, message: impl Into<String>) -> Response {
    (
        status,
        Json(json!({"error_code": code, "message": message.into()})),
    )
        .into_response()
}

async fn health(State(s): State<Shared>) -> Response {
    let db_ok = match &s.db {
        Some(db) => sqlx::query("SELECT 1").execute(db).await.is_ok(),
        None => false,
    };
    let stuck = s.engine.stuck_runs();
    let healthy = stuck < STUCK_LIMIT && (s.db.is_none() || db_ok);
    let body = json!({
        "status": if healthy { "ok" } else { "degraded" },
        "version": VERSION,
        "commit": option_env!("SOURCE_COMMIT").unwrap_or("unknown"),
        "database": if s.db.is_none() { "disabled" } else if db_ok { "ok" } else { "error" },
        "stuck_scans": stuck,
    });
    let code = if healthy {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (code, Json(body)).into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyzeIn {
    source: String,
}

async fn analyze(
    State(s): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<AnalyzeIn>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let ip = client_ip(&s, &headers, peer);
    let keyed = match api_key_ok(&s, &headers) {
        Some(true) => true,
        Some(false) => {
            return err(
                StatusCode::UNAUTHORIZED,
                "INVALID_API_KEY",
                "unknown API key",
            )
        }
        None => false,
    };
    let limiter = if keyed {
        &s.analyze_keyed
    } else {
        &s.analyze_anon
    };
    if let Err(retry) = limiter.check(&ip) {
        let mut r = err(
            StatusCode::TOO_MANY_REQUESTS,
            "RATE_LIMITED",
            "too many requests",
        );
        r.headers_mut()
            .insert("retry-after", HeaderValue::from(retry));
        return r;
    }
    let Json(input) = match body {
        Ok(b) => b,
        Err(e) => return err(e.status(), "INVALID_REQUEST", e.body_text()),
    };

    let started = Instant::now();
    let result = s.engine.scan(input.source).await;
    let ms = started.elapsed().as_millis() as i64;

    let (outcome, findings, resp) = match result {
        Ok(report) if report.parse_error.is_some() => (
            "parse_error",
            0,
            // Not a clean result: the file could not be analysed.
            (StatusCode::UNPROCESSABLE_ENTITY, Json(json!(report))).into_response(),
        ),
        Ok(report) => {
            let n = report.findings.len() as i32;
            ("ok", n, Json(json!(report)).into_response())
        }
        Err(EngineError::Empty) => (
            "rejected",
            0,
            err(StatusCode::BAD_REQUEST, "EMPTY_SOURCE", "source is empty"),
        ),
        Err(EngineError::TooLarge(n)) => (
            "rejected",
            0,
            err(
                StatusCode::PAYLOAD_TOO_LARGE,
                "SOURCE_TOO_LARGE",
                format!("{n} bytes; limit is {MAX_SOURCE_BYTES}"),
            ),
        ),
        Err(EngineError::TooDeep(d)) => (
            "rejected",
            0,
            err(
                StatusCode::UNPROCESSABLE_ENTITY,
                "NESTING_TOO_DEEP",
                format!("nesting depth {d} exceeds the limit"),
            ),
        ),
        Err(EngineError::Rejected(m)) => (
            "rejected",
            0,
            err(StatusCode::BAD_REQUEST, "INVALID_INPUT", m),
        ),
        Err(EngineError::Busy) => (
            "rejected",
            0,
            err(
                StatusCode::SERVICE_UNAVAILABLE,
                "BUSY",
                "all analysis slots are in use, retry shortly",
            ),
        ),
        Err(EngineError::Timeout) => (
            "timeout",
            0,
            err(
                StatusCode::GATEWAY_TIMEOUT,
                "TIMEOUT",
                "analysis took too long",
            ),
        ),
        Err(EngineError::Panicked) => (
            "error",
            0,
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ENGINE_ERROR",
                "analysis failed",
            ),
        ),
    };

    if let Some(db) = s.db.clone() {
        let hash = caller_hash(&s.salt, &ip);
        tokio::spawn(async move {
            let _ = sqlx::query(
                "INSERT INTO analyze_calls (keyed, outcome, duration_ms, findings, caller_day_hash) VALUES ($1,$2,$3,$4,$5)",
            )
            .bind(keyed)
            .bind(outcome)
            .bind(ms)
            .bind(findings)
            .bind(hash)
            .execute(&db)
            .await;
        });
    }
    resp
}

async fn telemetry_in(
    State(s): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<telemetry::TelemetryIn>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(db) = s.db.clone() else {
        return err(
            StatusCode::SERVICE_UNAVAILABLE,
            "TELEMETRY_DISABLED",
            "telemetry storage is not configured",
        );
    };
    let ip = client_ip(&s, &headers, peer);
    if s.telemetry_limit.check(&ip).is_err() {
        return err(
            StatusCode::TOO_MANY_REQUESTS,
            "RATE_LIMITED",
            "too many requests",
        );
    }
    let Json(p) = match body {
        Ok(b) => b,
        Err(e) => return err(StatusCode::BAD_REQUEST, "INVALID_REQUEST", e.body_text()),
    };
    let ev = match telemetry::validate(p) {
        Ok(ev) => ev,
        Err(m) => return err(StatusCode::BAD_REQUEST, "INVALID_TELEMETRY", m),
    };
    let res = sqlx::query(
        "INSERT INTO telemetry_events (client, tool_version, os, ci, duration_ms, rule_ids, caller_day_hash) VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(&ev.client)
    .bind(&ev.tool_version)
    .bind(&ev.os)
    .bind(ev.ci)
    .bind(ev.duration_ms)
    .bind(&ev.rule_ids)
    .bind(caller_hash(&s.salt, &ip))
    .execute(&db)
    .await;
    match res {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => {
            tracing::error!(error = %e, "telemetry insert failed");
            err(
                StatusCode::SERVICE_UNAVAILABLE,
                "STORAGE_ERROR",
                "could not store event",
            )
        }
    }
}

async fn stats_out(State(s): State<Shared>) -> Response {
    let Some(db) = &s.db else {
        return err(
            StatusCode::SERVICE_UNAVAILABLE,
            "STATS_DISABLED",
            "stats storage is not configured",
        );
    };
    match stats::public_stats(db).await {
        Ok(v) => {
            let mut r = Json(v).into_response();
            r.headers_mut().insert(
                "cache-control",
                HeaderValue::from_static("public, max-age=300"),
            );
            r
        }
        Err(e) => {
            tracing::error!(error = %e, "stats query failed");
            err(
                StatusCode::SERVICE_UNAVAILABLE,
                "STORAGE_ERROR",
                "could not read stats",
            )
        }
    }
}

#[cfg(test)]
mod tests;
