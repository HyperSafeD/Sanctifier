//! Public aggregates and data retention.

use serde_json::{json, Value};
use sqlx::{PgPool, Row};

/// Raw events are kept 90 days (docs/privacy/telemetry.md); aggregates are
/// computed from what remains.
pub const RETENTION_DAYS: i32 = 90;

/// Development and test builds (`0.0.0…`, `…-dev`, smoke tests) are not usage:
/// every public telemetry aggregate excludes them. Hosted analyze calls carry
/// no version and are counted as they are.
pub async fn public_stats(db: &PgPool) -> Result<Value, sqlx::Error> {
    let daily = sqlx::query(
        "SELECT day::text AS day, client, count(*)::bigint AS runs, count(DISTINCT caller_day_hash)::bigint AS callers
         FROM telemetry_events WHERE day > CURRENT_DATE - $1::int
           AND tool_version NOT LIKE '0.0.0%' AND tool_version !~* '(dev|test|smoke)'
         GROUP BY day, client ORDER BY day, client",
    )
    .bind(RETENTION_DAYS)
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| {
        json!({
            "day": r.get::<String, _>("day"),
            "client": r.get::<String, _>("client"),
            "runs": r.get::<i64, _>("runs"),
            "distinct_callers": r.get::<i64, _>("callers"),
        })
    })
    .collect::<Vec<_>>();

    let top_rules = sqlx::query(
        "SELECT rule, count(*)::bigint AS n FROM telemetry_events, unnest(rule_ids) AS rule
         WHERE day > CURRENT_DATE - 30 AND tool_version NOT LIKE '0.0.0%' AND tool_version !~* '(dev|test|smoke)'
         GROUP BY rule ORDER BY n DESC LIMIT 10",
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| json!({"rule": r.get::<String, _>("rule"), "runs": r.get::<i64, _>("n")}))
    .collect::<Vec<_>>();

    let versions = sqlx::query(
        "SELECT tool_version, count(*)::bigint AS n FROM telemetry_events
         WHERE day > CURRENT_DATE - 30 AND tool_version NOT LIKE '0.0.0%' AND tool_version !~* '(dev|test|smoke)'
         GROUP BY tool_version ORDER BY n DESC LIMIT 10",
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| json!({"version": r.get::<String, _>("tool_version"), "runs": r.get::<i64, _>("n")}))
    .collect::<Vec<_>>();

    let api = sqlx::query(
        "SELECT outcome, count(*)::bigint AS n FROM analyze_calls
         WHERE day > CURRENT_DATE - 30 GROUP BY outcome ORDER BY outcome",
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| json!({"outcome": r.get::<String, _>("outcome"), "calls": r.get::<i64, _>("n")}))
    .collect::<Vec<_>>();

    Ok(json!({
        "note": "Opt-in telemetry only; real usage is higher. Development and test builds are excluded. distinct_callers is per UTC day (hashes rotate daily).",
        "retention_days": RETENTION_DAYS,
        "daily": daily,
        "top_rules_30d": top_rules,
        "versions_30d": versions,
        "hosted_analyze_30d": api,
        "generated_at": chrono::Utc::now().to_rfc3339(),
    }))
}

pub async fn retention_task(db: PgPool) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(6 * 3600));
    loop {
        tick.tick().await;
        for table in ["telemetry_events", "analyze_calls"] {
            let q = format!("DELETE FROM {table} WHERE day < CURRENT_DATE - $1::int");
            if let Err(e) = sqlx::query(&q).bind(RETENTION_DAYS).execute(&db).await {
                tracing::warn!(error = %e, table, "retention cleanup failed");
            }
        }
    }
}
