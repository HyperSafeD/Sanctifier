//! End-to-end tests for the post-quantum rules (PQ001–PQ006, #2258) through
//! the default [`RuleRegistry`], the dispatch path the CLI uses.
//!
//! * `fixtures/pq/pq_vault_vulnerable.rs` has one vulnerable function per rule;
//!   each rule must fire on exactly the function written for it.
//! * `fixtures/pq/pq_guardian_safe.rs` is a correct ML-DSA-65 contract; no PQ
//!   rule may fire on it.

use sanctifier_core::rules::{RuleRegistry, RuleViolation};
use std::path::PathBuf;

const PQ_RULES: [&str; 6] = [
    "pq_classical_only_authority",
    "pq_ml_dsa_replay",
    "pq_key_rotation",
    "pq_signature_downgrade",
    "pq_bn254_only_guard",
    "pq_ml_dsa_size_mismatch",
];

fn run(fixture: &str) -> Vec<RuleViolation> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pq")
        .join(fixture);
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
    let registry = RuleRegistry::with_default_rules();
    for rule in PQ_RULES {
        assert!(
            registry.available_rules().contains(&rule),
            "`{rule}` is not registered in the default rule set"
        );
    }
    registry
        .run_all(&source)
        .into_iter()
        .filter(|v| v.rule_name.starts_with("pq_"))
        .collect()
}

fn function_of(v: &RuleViolation) -> &str {
    v.location.split(':').next().unwrap_or("")
}

#[test]
fn each_pq_rule_fires_on_its_vulnerable_function() {
    let findings = run("pq_vault_vulnerable.rs");
    let expected = [
        ("pq_classical_only_authority", "upgrade"),
        ("pq_ml_dsa_replay", "withdraw"),
        ("pq_key_rotation", "set_pq_key"),
        ("pq_signature_downgrade", "execute"),
        ("pq_bn254_only_guard", "claim"),
        ("pq_ml_dsa_size_mismatch", "verify_raw"),
    ];
    for (rule, func) in expected {
        let hits: Vec<&RuleViolation> = findings.iter().filter(|v| v.rule_name == rule).collect();
        assert_eq!(hits.len(), 1, "`{rule}` should fire once, got {:#?}", hits);
        assert_eq!(
            function_of(hits[0]),
            func,
            "`{rule}` fired on the wrong function"
        );
    }
    assert_eq!(
        findings.len(),
        expected.len(),
        "unexpected PQ findings: {findings:#?}"
    );
}

#[test]
fn no_pq_rule_fires_on_a_correct_ml_dsa_contract() {
    let findings = run("pq_guardian_safe.rs");
    assert!(
        findings.is_empty(),
        "PQ rules fired on the safe guardian: {findings:#?}"
    );
}
