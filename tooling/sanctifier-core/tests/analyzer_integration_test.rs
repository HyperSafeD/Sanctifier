//! Integration tests for the core rule engine against mock contracts.
//!
//! These tests verify the analyzer produces correct JSON output when run
//! against minimal Soroban contracts with known vulnerabilities.

use sanctifier_core::rules::{RuleRegistry, RuleViolation, Severity};
use std::path::PathBuf;

// ── Fixture helpers ────────────────────────────────────────────────────────────

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

/// Run every default rule against `name` from the shared `tests/fixtures`
/// directory. Returns an error when the fixture cannot be read.
fn analyze_fixture(name: &str) -> Result<Vec<RuleViolation>, String> {
    let path = fixture_path(name);
    let source =
        std::fs::read_to_string(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let registry = RuleRegistry::with_default_rules();
    Ok(registry.run_all(&source))
}

// ── Analyzer integration tests ─────────────────────────────────────────────────

#[test]
fn analyzer_detects_auth_gap_in_fixture() {
    let findings = analyze_fixture("auth_gap_contract.rs").expect("analyzer failed");
    assert!(
        !findings.is_empty(),
        "analyzer should detect findings in auth_gap_contract"
    );
    let auth_findings: Vec<_> = findings
        .iter()
        .filter(|f| f.rule_name == "auth_gap")
        .collect();
    assert!(
        !auth_findings.is_empty(),
        "should detect an auth_gap finding in auth_gap_contract"
    );
}

#[test]
fn analyzer_detects_overflow_in_fixture() {
    let findings = analyze_fixture("overflow_contract.rs").expect("analyzer failed");
    let overflow_findings: Vec<_> = findings
        .iter()
        .filter(|f| f.rule_name == "arithmetic_overflow")
        .collect();
    assert!(
        !overflow_findings.is_empty(),
        "should detect an arithmetic_overflow finding in overflow_contract"
    );
}

#[test]
fn analyzer_passes_clean_contract() {
    let findings = analyze_fixture("clean_token.rs").expect("analyzer failed");
    let critical_findings: Vec<_> = findings
        .iter()
        .filter(|f| matches!(f.severity, Severity::Critical | Severity::High))
        .collect();
    assert!(
        critical_findings.is_empty(),
        "clean_token should have no critical/high findings, got: {:?}",
        critical_findings
    );
}

#[test]
fn analyzer_json_output_is_valid() {
    let findings = analyze_fixture("minimal_contract.rs").expect("analyzer failed");
    let json = serde_json::to_string(&findings);
    assert!(
        json.is_ok(),
        "analyzer output should serialize to valid JSON"
    );
}

#[test]
fn analyzer_handles_missing_file_gracefully() {
    let nonexistent = fixture_path("nonexistent_contract.rs");
    let result = analyze_fixture("nonexistent_contract.rs");
    assert!(result.is_err(), "analyzer should error on missing file");
    assert!(!nonexistent.exists());
}
