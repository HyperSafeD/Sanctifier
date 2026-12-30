//! Opt-in telemetry intake. Accepts only the documented fields
//! (see docs/privacy/telemetry.md) and stores no IP address.

use serde::Deserialize;

pub const CLIENTS: [&str; 5] = ["cli", "action", "vscode", "web", "api"];
const MAX_RULE_IDS: usize = 200;
const MAX_RULE_ID_LEN: usize = 64;
const MAX_VERSION_LEN: usize = 32;
const OS_VALUES: [&str; 4] = ["linux", "macos", "windows", "other"];

/// Payload sent by the CLI (`tooling/sanctifier-cli/src/telemetry.rs`):
/// `{tool_version, duration_ms, rule_ids}` plus the optional `client`, `os`, `ci`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TelemetryIn {
    pub tool_version: String,
    pub duration_ms: u64,
    #[serde(default)]
    pub rule_ids: Vec<String>,
    #[serde(default)]
    pub client: Option<String>,
    #[serde(default)]
    pub os: Option<String>,
    #[serde(default)]
    pub ci: Option<bool>,
}

#[derive(Debug, PartialEq)]
pub struct TelemetryEvent {
    pub client: String,
    pub tool_version: String,
    pub os: Option<String>,
    pub ci: bool,
    pub duration_ms: i64,
    pub rule_ids: Vec<String>,
}

pub fn validate(p: TelemetryIn) -> Result<TelemetryEvent, String> {
    let version = p.tool_version.trim();
    if version.is_empty()
        || version.len() > MAX_VERSION_LEN
        || !version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c))
    {
        return Err("tool_version must be a short semver-like string".into());
    }
    let client = p
        .client
        .unwrap_or_else(|| "cli".into())
        .to_ascii_lowercase();
    if !CLIENTS.contains(&client.as_str()) {
        return Err(format!("client must be one of {CLIENTS:?}"));
    }
    let os = match p.os.map(|o| o.to_ascii_lowercase()) {
        None => None,
        Some(o) if OS_VALUES.contains(&o.as_str()) => Some(o),
        Some(_) => return Err(format!("os must be one of {OS_VALUES:?}")),
    };
    if p.rule_ids.len() > MAX_RULE_IDS {
        return Err("too many rule_ids".into());
    }
    let mut rule_ids = Vec::with_capacity(p.rule_ids.len());
    for r in p.rule_ids {
        let ok = !r.is_empty()
            && r.len() <= MAX_RULE_ID_LEN
            && r.chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-:.".contains(c));
        if !ok {
            return Err("rule_ids must be short identifiers".into());
        }
        rule_ids.push(r);
    }
    rule_ids.sort();
    rule_ids.dedup();
    Ok(TelemetryEvent {
        client,
        tool_version: version.to_string(),
        os,
        ci: p.ci.unwrap_or(false),
        duration_ms: p.duration_ms.min(86_400_000) as i64,
        rule_ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(json: &str) -> Result<TelemetryIn, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[test]
    fn accepts_the_cli_payload() {
        let p = input(
            r#"{"tool_version":"0.1.0","duration_ms":12,"rule_ids":["S001","auth_gap","S001"]}"#,
        )
        .unwrap();
        let e = validate(p).unwrap();
        assert_eq!(e.client, "cli");
        assert_eq!(e.rule_ids, vec!["S001", "auth_gap"]);
    }

    #[test]
    fn rejects_unknown_fields_so_nothing_extra_is_collected() {
        assert!(
            input(r#"{"tool_version":"0.1.0","duration_ms":1,"path":"/home/me/x.rs"}"#).is_err()
        );
    }

    #[test]
    fn rejects_bad_values() {
        for bad in [
            r#"{"tool_version":"","duration_ms":1}"#,
            r#"{"tool_version":"0.1.0 rm -rf","duration_ms":1}"#,
            r#"{"tool_version":"0.1.0","duration_ms":1,"client":"browser-ext"}"#,
            r#"{"tool_version":"0.1.0","duration_ms":1,"os":"plan9"}"#,
            r#"{"tool_version":"0.1.0","duration_ms":1,"rule_ids":["<script>"]}"#,
        ] {
            assert!(validate(input(bad).unwrap()).is_err(), "{bad}");
        }
    }
}
