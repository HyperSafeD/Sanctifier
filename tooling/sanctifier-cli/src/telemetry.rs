//! Opt-in usage telemetry. The payload is documented field by field in
//! `docs/privacy/telemetry.md`; keep the two in step.

use sanctifier_core::rules::RuleRegistry;
use serde::Serialize;
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tracing::{debug, warn};

pub const DEFAULT_ENDPOINT: &str = "https://api-production-ae375335.up.railway.app/v1/telemetry";
const TIMEOUT: Duration = Duration::from_secs(2);
/// The collector rejects events with more rule IDs than this.
const MAX_RULE_IDS: usize = 200;
const NOTICE: &str = "Sanctifier sent anonymous usage data (version, OS, scan time, matched \
     built-in rule IDs, whether this is CI; never code, paths or names). \
     To turn it off, set SANCTIFIER_TELEMETRY=0.";

static ENABLED_BY_FLAG: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
pub struct AnalysisTelemetry {
    pub client: &'static str,
    pub tool_version: String,
    pub os: &'static str,
    pub ci: bool,
    pub duration_ms: u64,
    pub rule_ids: Vec<String>,
}

impl AnalysisTelemetry {
    pub fn new(duration_ms: u64, matched_rules: impl IntoIterator<Item = String>) -> Self {
        Self {
            client: client_name(env::var("SANCTIFIER_TELEMETRY_CLIENT").ok().as_deref()),
            tool_version: sanitize_version(env!("CARGO_PKG_VERSION")),
            os: os_name(env::consts::OS),
            ci: is_truthy(env::var("CI").ok().as_deref()),
            duration_ms,
            rule_ids: built_in_rule_ids(matched_rules),
        }
    }
}

/// Record `sanctifier --telemetry`, which opts in for this run only.
pub fn enable_for_this_run() {
    ENABLED_BY_FLAG.store(true, Ordering::Relaxed);
}

/// Whether telemetry may be sent, given the project's `telemetry` setting.
pub fn is_enabled(config_opt_in: bool) -> bool {
    decide(
        env::var("SANCTIFIER_TELEMETRY").ok().as_deref(),
        ENABLED_BY_FLAG.load(Ordering::Relaxed) || config_opt_in,
    )
}

/// `SANCTIFIER_TELEMETRY` overrides everything else. A value we do not
/// recognise counts as "off".
fn decide(env_value: Option<&str>, opted_in: bool) -> bool {
    match env_value.map(str::trim) {
        None | Some("") => opted_in,
        value => is_truthy(value),
    }
}

fn is_truthy(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "on" | "yes"
        )
    })
}

fn client_name(requested: Option<&str>) -> &'static str {
    match requested {
        Some("action") => "action",
        _ => "cli",
    }
}

fn os_name(os: &str) -> &'static str {
    match os {
        "linux" => "linux",
        "macos" => "macos",
        "windows" => "windows",
        _ => "other",
    }
}

/// Keep only rules that ship with Sanctifier: a custom rule's name could
/// identify a project.
fn built_in_rule_ids(matched: impl IntoIterator<Item = String>) -> Vec<String> {
    let registry = RuleRegistry::with_default_rules();
    let known: BTreeSet<&str> = registry.available_rules().into_iter().collect();
    let ids: BTreeSet<String> = matched
        .into_iter()
        .filter(|id| known.contains(id.as_str()))
        .collect();
    ids.into_iter().take(MAX_RULE_IDS).collect()
}

/// Strip pre-release and build metadata: `1.2.3-rc.1+abc` becomes `1.2.3`.
pub fn sanitize_version(version: &str) -> String {
    version
        .split(['-', '+'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Send one event. Waits at most two seconds and never fails the caller.
/// `structured_logs` keeps stderr machine-readable for JSON output.
pub fn send(payload: &AnalysisTelemetry, structured_logs: bool) {
    let endpoint = env::var("SANCTIFIER_TELEMETRY_URL")
        .ok()
        .filter(|url| !url.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_ENDPOINT.to_string());
    if let Err(err) = post(&endpoint, payload) {
        debug!(target: "sanctifier", error = %err, "Telemetry was not delivered");
        return;
    }
    if first_time(notice_marker().as_deref()) {
        if structured_logs {
            warn!(target: "sanctifier", "{NOTICE}");
        } else {
            eprintln!("{NOTICE}");
        }
    }
}

fn post(endpoint: &str, payload: &AnalysisTelemetry) -> anyhow::Result<()> {
    reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .build()?
        .post(endpoint)
        .json(payload)
        .send()?
        .error_for_status()?;
    Ok(())
}

fn notice_marker() -> Option<PathBuf> {
    let non_empty = |name| {
        env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    non_empty("XDG_CONFIG_HOME")
        .or_else(|| non_empty("APPDATA"))
        .or_else(|| non_empty("HOME").map(|home| home.join(".config")))
        .map(|dir| dir.join("sanctifier").join("telemetry-notice-shown"))
}

/// True until the marker file exists. If it cannot be written, the notice
/// repeats rather than being lost.
fn first_time(marker: Option<&Path>) -> bool {
    let Some(marker) = marker else { return true };
    if marker.exists() {
        return false;
    }
    if let Some(dir) = marker.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(marker, "");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_has_only_the_documented_fields() {
        let payload = AnalysisTelemetry::new(12, ["auth_gap".to_string()]);
        let json = serde_json::to_value(&payload).unwrap();
        let fields: BTreeSet<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            fields,
            BTreeSet::from([
                "ci",
                "client",
                "duration_ms",
                "os",
                "rule_ids",
                "tool_version"
            ])
        );

        let doc = include_str!("../../../docs/privacy/telemetry.md");
        for field in fields {
            assert!(
                doc.contains(&format!("| `{field}` |")),
                "{field} is not documented"
            );
        }
    }

    #[test]
    fn custom_rule_names_are_dropped_and_ids_are_unique() {
        let ids = built_in_rule_ids(
            [
                "panic_detection",
                "acme_secret_vault",
                "auth_gap",
                "auth_gap",
            ]
            .map(String::from),
        );
        assert_eq!(ids, ["auth_gap", "panic_detection"]);
    }

    #[test]
    fn environment_variable_overrides_every_opt_in() {
        assert!(!decide(None, false));
        assert!(decide(None, true));
        assert!(decide(Some(""), true));
        for off in ["0", "false", "off", "no", "nonsense"] {
            assert!(!decide(Some(off), true), "{off}");
        }
        assert!(decide(Some("1"), false));
    }

    #[test]
    fn version_drops_prerelease_and_build_metadata() {
        for version in ["1.2.3", "1.2.3+abc", "1.2.3-rc.1", "1.2.3-rc.1+abc"] {
            assert_eq!(sanitize_version(version), "1.2.3");
        }
    }

    #[test]
    fn client_and_os_stay_within_the_accepted_values() {
        assert_eq!(client_name(None), "cli");
        assert_eq!(client_name(Some("action")), "action");
        assert_eq!(client_name(Some("my-company")), "cli");
        assert_eq!(os_name("macos"), "macos");
        assert_eq!(os_name("freebsd"), "other");
    }

    #[test]
    fn notice_shows_once() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("sanctifier").join("shown");
        assert!(first_time(Some(&marker)));
        assert!(!first_time(Some(&marker)));
    }
}
