#![allow(dead_code)]
use std::path::Path;

/// Validate a SARIF 2.1.0 JSON value against the bundled schema.
/// Returns `Ok(())` on success, or an error listing the validation failures.
pub fn validate_sarif(value: &serde_json::Value) -> anyhow::Result<()> {
    let schema_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("schemas").join("sarif-2.1.0.json"))
        .unwrap_or_else(|| Path::new("schemas/sarif-2.1.0.json").to_path_buf());

    let schema_text = std::fs::read_to_string(&schema_path).map_err(|e| {
        anyhow::anyhow!(
            "Cannot read SARIF schema at {}: {}",
            schema_path.display(),
            e
        )
    })?;

    let schema: serde_json::Value = serde_json::from_str(&schema_text)
        .map_err(|e| anyhow::anyhow!("Invalid SARIF schema JSON: {}", e))?;

    let compiled = jsonschema::JSONSchema::compile(&schema)
        .map_err(|e| anyhow::anyhow!("Failed to compile SARIF schema: {}", e))?;

    let result = compiled.validate(value);
    if let Err(errors) = result {
        let mut msgs: Vec<String> = errors
            .map(|e| format!("  - {}: {}", e.instance_path, e))
            .collect();
        msgs.sort();
        anyhow::bail!(
            "SARIF 2.1.0 validation failed ({} error(s)):\n{}",
            msgs.len(),
            msgs.join("\n")
        );
    }

    Ok(())
}

/// Map a finding severity to a SARIF result `level`.
fn sarif_level(severity: sanctifier_core::finding_codes::FindingSeverity) -> &'static str {
    use sanctifier_core::finding_codes::FindingSeverity;
    match severity {
        FindingSeverity::Critical => "error",
        FindingSeverity::High => "warning",
        FindingSeverity::Medium | FindingSeverity::Low | FindingSeverity::Info => "note",
    }
}

/// Build the SARIF `tool.driver.rules` array for the distinct rule IDs
/// referenced by `results`, in first-seen order. GitHub code scanning uses
/// this metadata to label and link alerts, so every ruleId that appears in
/// `results` gets an entry.
fn build_rules(results: &[serde_json::Value]) -> Vec<serde_json::Value> {
    use sanctifier_core::finding_codes::{code_for_rule_name, lookup_finding_code};

    let mut seen: Vec<String> = Vec::new();
    let mut levels: std::collections::HashMap<String, &'static str> =
        std::collections::HashMap::new();
    for result in results {
        let Some(rule_id) = result.get("ruleId").and_then(|v| v.as_str()) else {
            continue;
        };
        if !seen.iter().any(|s| s == rule_id) {
            seen.push(rule_id.to_string());
        }
        if let Some(level) = result.get("level").and_then(|v| v.as_str()) {
            levels.entry(rule_id.to_string()).or_insert(match level {
                "error" => "error",
                "warning" => "warning",
                _ => "note",
            });
        }
    }

    seen.into_iter()
        .map(|rule_id| {
            if rule_id == "parse_error" {
                return serde_json::json!({
                    "id": "parse_error",
                    "name": "ParseError",
                    "shortDescription": { "text": "File could not be parsed as Rust" },
                    "fullDescription": { "text": "The file is not valid Rust syntax, so it could not be analysed. Findings for this file are incomplete; fix the syntax error and re-run." },
                    "helpUri": "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
                    "defaultConfiguration": { "level": "error" },
                    "properties": { "tags": ["syntax", "analysis-error"] }
                });
            }

            if let Some(finding) =
                code_for_rule_name(&rule_id).and_then(lookup_finding_code)
            {
                // Prefer the level the rule actually emitted in this run; the
                // catalog severity is the fallback.
                let level = levels
                    .get(&rule_id)
                    .copied()
                    .unwrap_or_else(|| sarif_level(finding.severity));
                return serde_json::json!({
                    "id": rule_id,
                    "name": finding.title.replace(' ', ""),
                    "shortDescription": { "text": finding.title },
                    "fullDescription": { "text": finding.description },
                    "helpUri": finding.doc_url,
                    "help": { "text": finding.remediation },
                    "defaultConfiguration": { "level": level },
                    "properties": {
                        "code": finding.code,
                        "category": finding.category,
                        "tags": ["security", finding.category]
                    }
                });
            }

            // Rules without a published finding code still get an entry so
            // every result's ruleId resolves in code scanning.
            let level = levels.get(&rule_id).copied().unwrap_or("warning");
            serde_json::json!({
                "id": rule_id,
                "name": rule_id,
                "shortDescription": { "text": rule_id.replace('_', " ") },
                "helpUri": "https://github.com/HyperSafeD/Sanctifier/tree/main/docs/rules",
                "defaultConfiguration": { "level": level },
                "properties": { "tags": ["security"] }
            })
        })
        .collect()
}

/// Build a SARIF 2.1.0 log from findings data, including rule metadata for
/// every rule referenced by `results`.
pub fn build_sarif_log(
    tool_name: &str,
    tool_version: &str,
    results: Vec<serde_json::Value>,
) -> serde_json::Value {
    let network = std::env::var("SOROBAN_NETWORK")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "testnet".to_string());
    let rules = build_rules(&results);
    serde_json::json!({
        "$schema": "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": tool_name,
                    "version": tool_version,
                    "informationUri": "https://github.com/HyperSafeD/Sanctifier",
                    "properties": {
                        "network": network
                    },
                    "rules": rules
                }
            },
            "results": results
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(rule_id: &str, level: &str) -> serde_json::Value {
        serde_json::json!({
            "ruleId": rule_id,
            "level": level,
            "message": { "text": "msg" },
            "locations": []
        })
    }

    #[test]
    fn rules_array_covers_every_result_rule_id() {
        let results = vec![
            result("auth_gap", "error"),
            result("arithmetic_overflow", "warning"),
            result("parse_error", "error"),
            result("some_unknown_rule", "note"),
        ];
        let sarif = build_sarif_log("sanctifier", "0.1.0", results);
        let rules = sarif["runs"][0]["tool"]["driver"]["rules"]
            .as_array()
            .expect("rules must be an array");
        let ids: Vec<&str> = rules.iter().filter_map(|r| r["id"].as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "auth_gap",
                "arithmetic_overflow",
                "parse_error",
                "some_unknown_rule"
            ]
        );

        let auth = &rules[0];
        assert_eq!(auth["defaultConfiguration"]["level"], "error");
        assert_eq!(auth["properties"]["code"], "S001");
        assert!(auth["shortDescription"]["text"].is_string());
        assert!(auth["helpUri"].is_string());

        let arith = &rules[1];
        assert_eq!(arith["properties"]["code"], "S003");
        assert_eq!(arith["defaultConfiguration"]["level"], "warning");

        let parse = &rules[2];
        assert_eq!(parse["defaultConfiguration"]["level"], "error");
        assert!(parse["shortDescription"]["text"].is_string());

        let unknown = &rules[3];
        assert_eq!(unknown["defaultConfiguration"]["level"], "note");
    }

    #[test]
    fn empty_results_produce_empty_rules() {
        let sarif = build_sarif_log("sanctifier", "0.1.0", vec![]);
        assert_eq!(
            sarif["runs"][0]["tool"]["driver"]["rules"]
                .as_array()
                .map(|a| a.len()),
            Some(0)
        );
    }
}
