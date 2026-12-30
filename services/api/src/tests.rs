//! Router tests that need no database.

use super::*;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::Request;
use http_body_util::BodyExt;
use tower::ServiceExt;

const VULNERABLE: &str = r#"
#![no_std]
use soroban_sdk::{contract, contractimpl, symbol_short, Address, Env};

#[contract]
pub struct Vault;

#[contractimpl]
impl Vault {
    pub fn set_admin(env: Env, new_admin: Address) {
        env.storage().instance().set(&symbol_short!("admin"), &new_admin);
    }
}
"#;

fn state(anon_per_min: u32) -> Shared {
    Arc::new(AppState {
        engine: Engine::new(2, Duration::from_secs(10)),
        db: None,
        salt: String::new(),
        api_keys: vec!["k".repeat(32)],
        ip_header: "x-real-ip".into(),
        analyze_anon: RateLimiter::per_minute(anon_per_min),
        analyze_keyed: RateLimiter::per_minute(100),
        telemetry_limit: RateLimiter::per_minute(100),
    })
}

fn router(s: Shared) -> Router {
    app(s).layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 9))))
}

async fn call(r: Router, req: Request<Body>) -> (StatusCode, serde_json::Value) {
    let res = r.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

fn post(path: &str, body: serde_json::Value) -> Request<Body> {
    Request::post(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[tokio::test]
async fn health_ok_without_database() {
    let (code, body) = call(
        router(state(10)),
        Request::get("/health").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(body["database"], "disabled");
}

#[tokio::test]
async fn analyze_returns_the_scan_report() {
    let (code, body) = call(
        router(state(10)),
        post("/v1/analyze", json!({"source": VULNERABLE})),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{body}");
    assert!(
        body["findings"]
            .as_array()
            .map(|f| !f.is_empty())
            .unwrap_or(false),
        "{body}"
    );
}

#[tokio::test]
async fn broken_rust_is_not_reported_clean() {
    let (code, body) = call(
        router(state(10)),
        post("/v1/analyze", json!({"source": "fn x( {"})),
    )
    .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["parse_error"].is_string());
}

#[tokio::test]
async fn oversized_body_is_413() {
    let big = "a".repeat(MAX_SOURCE_BYTES + 10_000);
    let (code, _) = call(
        router(state(10)),
        post("/v1/analyze", json!({"source": big})),
    )
    .await;
    assert_eq!(code, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn deep_nesting_is_rejected_without_crashing() {
    let src = format!(
        "fn f() {{ let x = {}1{}; }}",
        "(".repeat(5000),
        ")".repeat(5000)
    );
    let (code, body) = call(
        router(state(10)),
        post("/v1/analyze", json!({"source": src})),
    )
    .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error_code"], "NESTING_TOO_DEEP");
}

#[tokio::test]
async fn anonymous_rate_limit_is_429_but_a_key_gets_through() {
    let s = state(1);
    let (first, _) = call(
        router(s.clone()),
        post("/v1/analyze", json!({"source": VULNERABLE})),
    )
    .await;
    assert_eq!(first, StatusCode::OK);
    let (second, _) = call(
        router(s.clone()),
        post("/v1/analyze", json!({"source": VULNERABLE})),
    )
    .await;
    assert_eq!(second, StatusCode::TOO_MANY_REQUESTS);
    let mut keyed = post("/v1/analyze", json!({"source": VULNERABLE}));
    keyed.headers_mut().insert(
        "authorization",
        format!("Bearer {}", "k".repeat(32)).parse().unwrap(),
    );
    let (third, _) = call(router(s), keyed).await;
    assert_eq!(third, StatusCode::OK);
}

#[tokio::test]
async fn wrong_key_is_401() {
    let mut req = post("/v1/analyze", json!({"source": VULNERABLE}));
    req.headers_mut()
        .insert("authorization", "Bearer nope".parse().unwrap());
    let (code, _) = call(router(state(10)), req).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn extra_fields_are_refused() {
    let (code, _) = call(
        router(state(10)),
        post("/v1/analyze", json!({"source": "x", "path": "/etc/passwd"})),
    )
    .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn telemetry_and_stats_are_503_without_database() {
    let (t, _) = call(
        router(state(10)),
        post(
            "/v1/telemetry",
            json!({"tool_version": "0.1.0", "duration_ms": 5}),
        ),
    )
    .await;
    assert_eq!(t, StatusCode::SERVICE_UNAVAILABLE);
    let (s, _) = call(
        router(state(10)),
        Request::get("/v1/stats").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn nesting_just_under_the_limit_is_analysed() {
    let n = engine::MAX_NESTING_DEPTH - 4;
    let src = format!("fn f() {{ let x = {}1{}; }}", "(".repeat(n), ")".repeat(n));
    let (code, body) = call(
        router(state(10)),
        post("/v1/analyze", json!({"source": src})),
    )
    .await;
    assert!(
        code == StatusCode::OK || code == StatusCode::UNPROCESSABLE_ENTITY,
        "{code} {body}"
    );
    assert_ne!(body["error_code"], "NESTING_TOO_DEEP");
}
