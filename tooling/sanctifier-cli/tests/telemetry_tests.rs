//! Telemetry end to end: a real `sanctifier` process against a local collector.

use assert_cmd::Command;
use mockito::{Matcher, Server, ServerGuard};
use std::fs;
use tempfile::TempDir;

const CONTRACT: &str = r#"
use soroban_sdk::{contract, contractimpl, Env};
#[contract]
pub struct SecretVault;
#[contractimpl]
impl SecretVault {
    pub fn boom(_env: Env) { panic!("internal detail"); }
}
"#;

fn project(config: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"secret-vault\"\nversion = \"0.1.0\"\n[dependencies]\nsoroban-sdk = \"20\"\n",
    )
    .unwrap();
    fs::write(dir.path().join("src/lib.rs"), CONTRACT).unwrap();
    fs::write(dir.path().join(".sanctify.toml"), config).unwrap();
    dir
}

/// A `sanctifier` command that can only ever reach `url`.
fn sanctifier(url: &str, home: &TempDir) -> Command {
    let mut cmd = Command::cargo_bin("sanctifier").unwrap();
    cmd.env("SANCTIFIER_TELEMETRY_URL", url)
        .env("XDG_CONFIG_HOME", home.path())
        .env_remove("SANCTIFIER_TELEMETRY")
        .env_remove("SANCTIFIER_TELEMETRY_CLIENT")
        .env_remove("RUST_LOG")
        .env("CI", "true");
    cmd
}

fn collector(expected_events: usize) -> (ServerGuard, mockito::Mock) {
    let mut server = Server::new();
    let mock = server
        .mock("POST", "/v1/telemetry")
        .match_request(|request| {
            let body = request.utf8_lossy_body().unwrap().into_owned();
            let json: serde_json::Value = serde_json::from_str(&body).unwrap();
            let rules = json["rule_ids"].as_array().unwrap();
            json.as_object().unwrap().len() == 6
                && json["ci"] == true
                && json["tool_version"] == env!("CARGO_PKG_VERSION")
                && rules.iter().any(|rule| rule == "panic_detection")
                && !body.contains("ecret")
                && !body.contains("lib.rs")
        })
        .match_header("content-type", Matcher::Regex("application/json".into()))
        .with_status(204)
        .expect(expected_events)
        .create();
    (server, mock)
}

#[test]
fn sends_nothing_by_default() {
    let (server, mock) = collector(0);
    let (dir, home) = (project(""), tempfile::tempdir().unwrap());
    let url = format!("{}/v1/telemetry", server.url());
    sanctifier(&url, &home)
        .arg("analyze")
        .arg(dir.path())
        .assert()
        .success();
    mock.assert();
}

#[test]
fn config_opt_in_sends_one_event_per_scan_and_shows_the_notice_once() {
    let (server, mock) = collector(3);
    let (dir, home) = (project("telemetry = true"), tempfile::tempdir().unwrap());
    let url = format!("{}/v1/telemetry", server.url());
    for (format, notice) in [("json", true), ("text", false), ("ndjson", false)] {
        let output = sanctifier(&url, &home)
            .args(["analyze", "--format", format])
            .arg(dir.path())
            .output()
            .unwrap();
        assert!(output.status.success());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            stderr.contains("SANCTIFIER_TELEMETRY=0"),
            notice,
            "{stderr}"
        );
        if format == "json" {
            serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap();
            for line in stderr.lines() {
                serde_json::from_str::<serde_json::Value>(line).unwrap();
            }
        }
    }
    mock.assert();
}

#[test]
fn flag_opts_in_for_one_run() {
    let (server, mock) = collector(1);
    let (dir, home) = (project(""), tempfile::tempdir().unwrap());
    let url = format!("{}/v1/telemetry", server.url());
    sanctifier(&url, &home)
        .args(["--telemetry", "analyze"])
        .arg(dir.path())
        .assert()
        .success();
    mock.assert();
}

#[test]
fn environment_opt_out_beats_config_and_flag() {
    let (server, mock) = collector(0);
    let (dir, home) = (project("telemetry = true"), tempfile::tempdir().unwrap());
    let url = format!("{}/v1/telemetry", server.url());
    sanctifier(&url, &home)
        .env("SANCTIFIER_TELEMETRY", "0")
        .args(["--telemetry", "analyze"])
        .arg(dir.path())
        .assert()
        .success();
    mock.assert();
}

#[test]
fn unreachable_collector_changes_neither_exit_code_nor_output() {
    let (dir, home) = (project("telemetry = true"), tempfile::tempdir().unwrap());
    let run = |telemetry: &str| {
        sanctifier("http://127.0.0.1:1/v1/telemetry", &home)
            .env("SANCTIFIER_TELEMETRY", telemetry)
            .args(["analyze", "--exit-code", "--min-severity", "low"])
            .arg(dir.path())
            .output()
            .unwrap()
    };
    let (on, off) = (run("1"), run("0"));
    assert_eq!(on.status.code(), Some(1));
    assert_eq!(on.status.code(), off.status.code());
    assert_eq!(on.stderr, off.stderr);
}
