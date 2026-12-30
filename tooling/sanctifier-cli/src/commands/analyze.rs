use crate::commands::color as c;
use crate::telemetry::{self, AnalysisTelemetry};
use crate::vulndb::{VulnDatabase, VulnMatch};
use clap::Args;
use colored::*;
use rayon::prelude::*;
use sanctifier_core::finding_codes;
use sanctifier_core::rules::RuleRegistry;
use sanctifier_core::{Analyzer, SanctifyConfig};
use sha2::{Digest, Sha256};
#[allow(unused_imports)]
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::info;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum SeverityLevel {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum AnalysisProfile {
    /// Report all findings; exit 1 on any
    Strict,
    /// Report findings but never exit 1
    Lenient,
    /// Full report mode for security audits
    Audit,
    /// Exit 1 only on critical or high findings
    Ci,
}

impl std::str::FromStr for SeverityLevel {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "critical" => Ok(Self::Critical),
            other => Err(format!("unknown severity: {}", other)),
        }
    }
}

impl AnalysisProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Lenient => "lenient",
            Self::Audit => "audit",
            Self::Ci => "ci",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Strict => "Report all findings, exit 1 on any",
            Self::Lenient => "Report findings but never exit 1",
            Self::Audit => "Full report mode for security audit output",
            Self::Ci => "Exit 1 only on critical or high findings",
        }
    }
}

#[derive(Args, Debug, Clone)]
pub struct AnalyzeArgs {
    /// Path to the contract directory or Cargo.toml
    #[arg(default_value = ".")]
    pub path: PathBuf,

    #[arg(short, long, default_value = "text")]
    pub format: String,
    /// Limit for ledger entry size in bytes
    #[arg(short, long, default_value = "64000")]
    pub limit: usize,
    /// Path to a custom vulnerability database JSON file
    #[arg(long)]
    pub vuln_db: Option<PathBuf>,
    /// Per-file analysis timeout in seconds (0 = no timeout)
    #[arg(short, long, default_value = "30")]
    pub timeout: u64,
    /// Webhook endpoint(s) to notify when scan completes
    #[arg(long = "webhook-url")]
    pub webhook_urls: Vec<String>,
    /// HMAC-SHA256 secret for signing webhook requests (#522)
    #[arg(long = "webhook-secret")]
    pub webhook_secret: Option<String>,
    /// Return non-zero exit code when findings meet or exceed severity threshold
    #[arg(long)]
    pub exit_code: bool,
    /// Minimum severity threshold for --exit-code (critical|high|medium|low)
    #[arg(long, value_enum, default_value_t = SeverityLevel::High)]
    pub min_severity: SeverityLevel,
    /// Disable incremental analysis cache
    //
    // No short flag: `-n` collides with the global `--network` flag
    // (main.rs's `Cli.network`, `global = true`), which clap only catches
    // via a debug_assert! that panics the very first time `analyze` runs in
    // a non-release build -- i.e. every invocation under `cargo test`/
    // `cargo run`. This made the entire `analyze` subcommand, and every
    // integration test that exercises it, fail unconditionally.
    #[arg(long)]
    pub no_cache: bool,
    /// Analysis profile preset — overrides --exit-code and --min-severity when set
    #[arg(long, value_enum)]
    pub profile: Option<AnalysisProfile>,
    /// Correlation request ID for structured logging and distributed tracing
    #[arg(long, env = "SANCTIFIER_REQUEST_ID")]
    pub request_id: Option<String>,
}

// ── Per-file result container ────────────────────────────────────────────────

/// All findings produced by analysing a single `.rs` file.
#[derive(Default, serde::Serialize, Clone, Debug)]
pub(crate) struct FileAnalysisResult {
    pub(crate) file_path: String,
    pub(crate) collisions: Vec<sanctifier_core::StorageCollisionIssue>,
    pub(crate) size_warnings: Vec<sanctifier_core::SizeWarning>,
    pub(crate) unsafe_patterns: Vec<sanctifier_core::UnsafePattern>,
    pub(crate) auth_gaps: Vec<sanctifier_core::AuthGapIssue>,
    pub(crate) panic_issues: Vec<sanctifier_core::PanicIssue>,
    pub(crate) arithmetic_issues: Vec<sanctifier_core::ArithmeticIssue>,
    pub(crate) custom_matches: Vec<sanctifier_core::CustomRuleMatch>,
    pub(crate) vuln_matches: Vec<VulnMatch>,
    pub(crate) event_issues: Vec<sanctifier_core::EventIssue>,
    pub(crate) unhandled_results: Vec<sanctifier_core::UnhandledResultIssue>,
    pub(crate) upgrade_reports: Vec<sanctifier_core::UpgradeReport>,
    pub(crate) smt_issues: Vec<sanctifier_core::SmtInvariantIssue>,
    pub(crate) truncation_bounds_issues: Vec<sanctifier_core::TruncationBoundsIssue>,
    pub(crate) sep41_checked_contracts: Vec<String>,
    pub(crate) sep41_issues: Vec<sanctifier_core::Sep41Issue>,
    pub(crate) variable_shadowing_violations: Vec<sanctifier_core::RuleViolation>,
    pub(crate) timed_out: bool,
    /// Set when the file could not be parsed as Rust. A file that fails to
    /// parse must never be reported as clean.
    pub(crate) parse_error: Option<String>,
}

/// Parse `content` as Rust source, returning the syntax error message on
/// failure. Every rule parses with `syn` internally and silently yields no
/// findings on malformed input, so this check is what turns an unparseable
/// file into a loud error instead of a false clean result.
pub(crate) fn parse_error(content: &str) -> Option<String> {
    syn::parse_file(content).err().map(|e| e.to_string())
}

// ── Entry point ──────────────────────────────────────────────────────────────

pub fn exec(args: AnalyzeArgs) -> anyhow::Result<()> {
    let profile = args.profile;
    let exit_code_flag = args.exit_code;
    let found_issues = run_analysis(args)?;
    if resolve_exit(profile, exit_code_flag, found_issues) {
        std::process::exit(crate::exit_codes::FINDINGS_FOUND);
    }
    Ok(())
}

/// Decide whether to exit with a non-zero code based on the active profile and
/// the `--exit-code` flag.  Profile overrides the flag when both are supplied.
fn resolve_exit(
    profile: Option<AnalysisProfile>,
    exit_code_flag: bool,
    found_issues: bool,
) -> bool {
    match profile {
        Some(AnalysisProfile::Strict) => found_issues,
        Some(AnalysisProfile::Lenient) | Some(AnalysisProfile::Audit) => false,
        Some(AnalysisProfile::Ci) => found_issues,
        // Without a profile, findings only fail the build when the caller
        // opts in with `--exit-code`.
        None => exit_code_flag && found_issues,
    }
}

const VALID_FORMATS: &[&str] = &["text", "json", "ndjson", "sarif"];

/// Run the full analysis and dispatch to the appropriate output format.
pub(crate) fn run_analysis(args: AnalyzeArgs) -> anyhow::Result<bool> {
    if !VALID_FORMATS.contains(&args.format.as_str()) {
        anyhow::bail!(
            "unknown output format {:?}; valid values are: {}",
            args.format,
            VALID_FORMATS.join(", ")
        );
    }
    if args.format == "ndjson" {
        return stream_ndjson(&args);
    }

    let start = Instant::now();
    let path = normalize_cli_path(args.path.clone());
    if !path.exists() {
        anyhow::bail!("path does not exist: {}", path.display());
    }
    if !is_soroban_project(&path) {
        eprintln!("No Soroban project found at {:?}", path);
        return Ok(false);
    }

    let request_id = args.request_id.clone().unwrap_or_else(|| {
        std::env::var("SANCTIFIER_REQUEST_ID").unwrap_or_else(|_| "req-cli-local".to_string())
    });

    info!(target: "sanctifier", request_id = %request_id, path = %path.display(), "Valid Soroban project found");
    info!(target: "sanctifier", request_id = %request_id, path = %path.display(), "Analyzing contract");

    let mut config = load_config(&path);
    config.ledger_limit = args.limit;
    let _analyzer = Arc::new(Analyzer::new(config.clone()));

    let _vuln_db = Arc::new(match &args.vuln_db {
        Some(db_path) => {
            info!(target: "sanctifier", path = %db_path.display(), "Loading custom vulnerability database");
            VulnDatabase::load(db_path)?
        }
        None => {
            let database = VulnDatabase::load_default();
            info!(target: "sanctifier", version = %database.version, "Loading built-in vulnerability database");
            database
        }
    });

    // When a single file is given, scan only that file — not its parent directory.
    let rs_files: Vec<PathBuf> = if path.is_file() {
        vec![path.clone()]
    } else {
        collect_rs_files(&path, &config.ignore_paths)
    };

    let registry = std::sync::Arc::new(RuleRegistry::with_default_rules());
    let analyzer = std::sync::Arc::new(Analyzer::new(config.clone()));

    // Parallelized with rayon (issue: implement parallel processing here) --
    // each file's registry/ledger-size/storage-collision passes are
    // independent, so this mirrors the Arc<Analyzer> + par_iter pattern
    // workspace.rs already uses for the same shape of per-file work.
    struct PerFileScan {
        file: String,
        parse_error: Option<String>,
        violations: Vec<sanctifier_core::RuleViolation>,
        size_warnings: usize,
        collisions: usize,
    }

    let per_file_results: Vec<PerFileScan> = rs_files
        .par_iter()
        .filter_map(|file_path| {
            let content = fs::read_to_string(file_path).ok()?;
            let file = file_path.display().to_string();
            // In JSON/SARIF log modes stderr must stay structured, so route the
            // progress line through the tracing subscriber. In text mode print it
            // directly so it is always visible regardless of the log level.
            if args.format == "json" || args.format == "sarif" {
                tracing::info!(target: "sanctifier", "Analyzing {}", file);
            } else {
                println!("Analyzing {}", file);
            }
            tracing::debug!(target: "sanctifier", "Scanning Rust source file: {}", file);
            if let Some(err) = parse_error(&content) {
                // Unparseable source cannot be analysed: report it loudly
                // instead of silently emitting zero findings.
                return Some(PerFileScan {
                    file,
                    parse_error: Some(err),
                    violations: Vec::new(),
                    size_warnings: 0,
                    collisions: 0,
                });
            }
            let violations = registry.run_all(&content);
            let size_warnings = analyzer.analyze_ledger_size(&content).len();
            let collisions = analyzer.scan_storage_collisions(&content).len();
            Some(PerFileScan {
                file,
                parse_error: None,
                violations,
                size_warnings,
                collisions,
            })
        })
        .collect();

    let mut all_violations: Vec<(String, sanctifier_core::RuleViolation)> = Vec::new();
    let mut parse_errors: Vec<(String, String)> = Vec::new();
    let mut size_warnings_total: usize = 0;
    let mut collision_total: usize = 0;

    for scan in per_file_results {
        if let Some(message) = scan.parse_error {
            parse_errors.push((scan.file, message));
            continue;
        }
        for v in scan.violations {
            all_violations.push((scan.file.clone(), v));
        }
        size_warnings_total += scan.size_warnings;
        collision_total += scan.collisions;
    }
    parse_errors.sort();

    let total = all_violations.len();
    let duration_ms = start.elapsed().as_millis() as u64;
    if telemetry::is_enabled(config.telemetry) {
        let matched = all_violations.iter().map(|(_, v)| v.rule_name.clone());
        let structured_logs = args.format == "json" || args.format == "sarif";
        telemetry::send(
            &AnalysisTelemetry::new(duration_ms, matched),
            structured_logs,
        );
    }

    // Notify webhooks (non-fatal)
    if !args.webhook_urls.is_empty() {
        use crate::commands::webhook::{
            send_scan_completed_webhooks, ScanWebhookPayload, ScanWebhookSummary, WebhookConfig,
        };
        let payload = ScanWebhookPayload {
            event: "scan_completed",
            project_path: path.display().to_string(),
            timestamp_unix: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                .to_string(),
            summary: ScanWebhookSummary {
                total_findings: total,
                has_critical: all_violations
                    .iter()
                    .any(|(_, v)| matches!(v.severity, sanctifier_core::Severity::Error)),
                has_high: all_violations
                    .iter()
                    .any(|(_, v)| matches!(v.severity, sanctifier_core::Severity::Warning)),
            },
        };
        let webhook_cfg = WebhookConfig {
            secret: args.webhook_secret.clone(),
            max_attempts: None,
        };
        let _ = send_scan_completed_webhooks(&args.webhook_urls, &payload, &webhook_cfg);
    }

    if args.format == "json" {
        let rule_violations: Vec<serde_json::Value> = all_violations
            .into_iter()
            .map(|(file, v)| {
                serde_json::json!({
                    "file": file,
                    "rule": v.rule_name,
                    "rule_name": v.rule_name,
                    "severity": format!("{:?}", v.severity),
                    "message": v.message,
                    "location": v.location,
                    "suggestion": v.suggestion,
                })
            })
            .collect();
        let parse_error_entries: Vec<serde_json::Value> = parse_errors
            .iter()
            .map(|(file, message)| {
                serde_json::json!({
                    "file": file,
                    "message": message,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "schema_version": "1.0.0",
                "sanctifier_version": env!("CARGO_PKG_VERSION"),
                "findings": rule_violations,
                "rule_violations": rule_violations,
                "parse_errors": parse_error_entries,
                "error_codes": finding_codes::all_finding_codes(),
                "summary": {
                    "total_findings": total,
                    "parse_errors": parse_errors.len(),
                    "duration_ms": duration_ms,
                    "version": env!("CARGO_PKG_VERSION"),
                },
            }))?
        );
    } else if args.format == "sarif" {
        let mut results: Vec<serde_json::Value> = all_violations
            .iter()
            .map(|(file, v)| {
                let level = match format!("{:?}", v.severity).as_str() {
                    "Critical" | "Error" => "error",
                    "High" | "Warning" => "warning",
                    _ => "note",
                };
                let msg = match &v.suggestion {
                    Some(s) => format!("{} — {}", v.message, s),
                    None => v.message.clone(),
                };
                let line_num: u64 = v
                    .location
                    .rsplit(':')
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1);

                serde_json::json!({
                    "ruleId": v.rule_name,
                    "level": level,
                    "message": { "text": msg },
                    "locations": [{
                        "physicalLocation": {
                            "artifactLocation": {
                                "uri": file,
                                "uriBaseId": "%SRCROOT%"
                            },
                            "region": {
                                "startLine": line_num
                            }
                        }
                    }]
                })
            })
            .collect();
        for (file, message) in &parse_errors {
            results.push(serde_json::json!({
                "ruleId": "parse_error",
                "level": "error",
                "message": {
                    "text": format!("failed to parse {}: {}", file, message)
                },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": {
                            "uri": file,
                            "uriBaseId": "%SRCROOT%"
                        },
                        "region": {
                            "startLine": 1
                        }
                    }
                }]
            }));
        }
        let sarif = crate::commands::sarif::build_sarif_log(
            "sanctifier",
            env!("CARGO_PKG_VERSION"),
            results,
        );
        println!("{}", serde_json::to_string_pretty(&sarif)?);
    } else {
        if let Some(profile) = args.profile {
            println!(
                "{} Profile: {} — {}",
                c::blue("ℹ"),
                c::bold(profile.as_str()),
                profile.description()
            );
        }
        let has_auth = all_violations
            .iter()
            .any(|(_, v)| v.rule_name.contains("auth"));
        let has_panic = all_violations
            .iter()
            .any(|(_, v)| v.rule_name.contains("panic"));
        let has_arith = all_violations
            .iter()
            .any(|(_, v)| v.rule_name.contains("arithmetic") || v.rule_name.contains("overflow"));
        if has_auth {
            println!("Found potential Authentication Gaps!");
        }
        if has_panic {
            println!("Found explicit Panics/Unwraps!");
        }
        if has_arith {
            println!("Found unchecked Arithmetic Operations!");
        }
        if !all_violations.is_empty() {
            println!("\n{} Found {} issue(s):", "⚠️".yellow(), total);
            for (file, v) in &all_violations {
                // Severity-colored arrow + location context (previously every
                // violation printed the same red arrow regardless of severity,
                // and v.location -- the field that actually carries the
                // fn/line context each rule already computes -- was silently
                // dropped from this output entirely).
                let arrow = match v.severity {
                    sanctifier_core::rules::Severity::Critical
                    | sanctifier_core::rules::Severity::Error => "->".red().bold(),
                    sanctifier_core::rules::Severity::High => "->".magenta().bold(),
                    sanctifier_core::rules::Severity::Warning => "->".yellow(),
                    sanctifier_core::rules::Severity::Info => "->".cyan(),
                    // Severity is #[non_exhaustive] -- a future variant falls
                    // back to plain red rather than failing to compile.
                    _ => "->".red(),
                };
                println!(
                    "   {} [{}] {}:{} ({:?}) — {}",
                    arrow,
                    v.rule_name.bold(),
                    file,
                    v.location,
                    v.severity,
                    v.message
                );
                if let Some(s) = &v.suggestion {
                    println!("      {} {}", "Suggestion:".green(), s);
                }
            }
        }
        if size_warnings_total == 0 {
            println!("No ledger size issues found.");
        }
        if collision_total == 0 {
            println!("No storage key collisions found.");
        }
        for (file, message) in &parse_errors {
            eprintln!(
                "{} failed to parse {}: {}",
                "ERROR:".red().bold(),
                file,
                message
            );
        }
        println!("\nStatic analysis complete.");
    }

    if !parse_errors.is_empty() {
        let files: Vec<&str> = parse_errors.iter().map(|(f, _)| f.as_str()).collect();
        anyhow::bail!(
            "failed to parse {} file(s): {} — results are incomplete",
            parse_errors.len(),
            files.join(", ")
        );
    }

    Ok(total > 0)
}

/// Stream one NDJSON line per finding immediately after each file is analysed.
/// Downstream tools (CI pipelines, log aggregators) can begin consuming output
/// without waiting for the full workspace scan to complete.
///
/// Each finding line:
/// ```json
/// {"event":"finding","file":"src/lib.rs","rule":"arithmetic_overflow","severity":"Warning","message":"...","location":"fn:5","suggestion":"..."}
/// ```
/// Terminal line:
/// ```json
/// {"event":"done","total_findings":12,"duration_ms":843}
/// ```
fn stream_ndjson(args: &AnalyzeArgs) -> anyhow::Result<bool> {
    let path = &args.path;
    if !is_soroban_project(path) {
        eprintln!("No Soroban project found at {:?}", path);
        return Ok(false);
    }

    let start = Instant::now();
    let config = load_config(path);
    let scan_root = if path.is_file() {
        path.parent().unwrap_or(path).to_path_buf()
    } else {
        path.clone()
    };
    let rs_files = collect_rs_files(&scan_root, &config.ignore_paths);
    let registry = std::sync::Arc::new(RuleRegistry::with_default_rules());
    let stdout = std::io::stdout();
    let total = std::sync::atomic::AtomicUsize::new(0);

    // Parallelized with rayon (issue #1472): each file's `registry.run_all`
    // pass is independent, mirroring the same Arc<Registry>/Arc<Analyzer> +
    // par_iter pattern the batch JSON/SARIF path above (`run_analysis`) and
    // `workspace.rs` already use for this shape of per-file work. Output is
    // still written one file's findings at a time — `Stdout::lock()` from
    // multiple threads simply blocks until available, so each file's
    // findings stay contiguous on the line, just not necessarily emitted in
    // directory-walk order (every line already carries its own `file` field,
    // so a streaming consumer isn't harmed by that reordering).
    let write_error: std::sync::Mutex<Option<std::io::Error>> = std::sync::Mutex::new(None);
    let parse_errors: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
    let matched_rules: std::sync::Mutex<BTreeSet<String>> = std::sync::Mutex::new(BTreeSet::new());
    rs_files.par_iter().for_each(|file_path| {
        let content = match fs::read_to_string(file_path) {
            Ok(c) => c,
            Err(_) => return,
        };
        let file_str = file_path.display().to_string();
        let mut out = stdout.lock();
        if let Some(err) = parse_error(&content) {
            parse_errors
                .lock()
                .unwrap()
                .push((file_str.clone(), err.clone()));
            let line = serde_json::json!({
                "event": "parse_error",
                "file": file_str,
                "message": err,
            });
            if let Err(e) = writeln!(out, "{}", line) {
                *write_error.lock().unwrap() = Some(e);
            }
            return;
        }
        let violations = registry.run_all(&content);
        matched_rules
            .lock()
            .unwrap()
            .extend(violations.iter().map(|v| v.rule_name.clone()));

        // Lock stdout once per file so all findings from this file are contiguous.
        for v in violations {
            total.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let line = serde_json::json!({
                "event": "finding",
                "file": file_str,
                "rule": v.rule_name,
                "severity": format!("{:?}", v.severity),
                "message": v.message,
                "location": v.location,
                "suggestion": v.suggestion,
            });
            if let Err(e) = writeln!(out, "{}", line) {
                *write_error.lock().unwrap() = Some(e);
                return;
            }
        }
        if let Err(e) = out.flush() {
            *write_error.lock().unwrap() = Some(e);
        }
    });
    if let Some(e) = write_error.into_inner().unwrap() {
        return Err(e.into());
    }
    let total = total.load(std::sync::atomic::Ordering::Relaxed);

    let duration_ms = start.elapsed().as_millis() as u64;
    let parse_errors = parse_errors.into_inner().unwrap();
    let mut out = stdout.lock();
    writeln!(
        out,
        "{}",
        serde_json::json!({
            "event": "done",
            "total_findings": total,
            "parse_errors": parse_errors.len(),
            "duration_ms": duration_ms,
        })
    )?;
    out.flush()?;
    drop(out);

    if telemetry::is_enabled(config.telemetry) {
        let matched = matched_rules.into_inner().unwrap();
        telemetry::send(&AnalysisTelemetry::new(duration_ms, matched), false);
    }

    if !parse_errors.is_empty() {
        let files: Vec<&str> = parse_errors.iter().map(|(f, _)| f.as_str()).collect();
        anyhow::bail!(
            "failed to parse {} file(s): {} — results are incomplete",
            parse_errors.len(),
            files.join(", ")
        );
    }

    Ok(total > 0)
}

#[allow(dead_code)]
fn walk_dir(
    dir: &Path,
    analyzer: &Analyzer,
    collisions: &mut Vec<sanctifier_core::StorageCollisionIssue>,
) -> anyhow::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk_dir(&path, analyzer, collisions)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            if let Ok(content) = fs::read_to_string(&path) {
                let file_name = path.display().to_string();
                let mut issues = analyzer.scan_storage_collisions(&content);
                for issue in &mut issues {
                    issue.location = format!("{}:{}", file_name, issue.location);
                }
                collisions.extend(issues);
            }
        }
    }
    Ok(())
}

// ── Analyse one file ─────────────────────────────────────────────────────────

pub(crate) fn analyze_single_file(
    analyzer: &Analyzer,
    vuln_db: &VulnDatabase,
    content: &str,
    file_name: &str,
) -> FileAnalysisResult {
    let mut res = FileAnalysisResult {
        file_path: file_name.to_string(),
        ..Default::default()
    };

    if let Some(err) = parse_error(content) {
        res.parse_error = Some(err);
        return res;
    }

    let mut c = analyzer.scan_storage_collisions(content);
    for i in &mut c {
        i.location = format!("{}:{}", file_name, i.location);
    }
    res.collisions = c;

    res.size_warnings = analyzer.analyze_ledger_size(content);

    let mut u = analyzer.analyze_unsafe_patterns(content);
    for i in &mut u {
        i.snippet = format!("{}:{}", file_name, i.snippet);
    }
    res.unsafe_patterns = u;

    for g in analyzer.scan_auth_gaps(content) {
        res.auth_gaps.push(sanctifier_core::AuthGapIssue {
            function_name: format!("{}:{}", file_name, g),
            location: file_name.to_string(),
        });
    }

    let mut p = analyzer.scan_panics(content);
    for i in &mut p {
        i.location = format!("{}:{}", file_name, i.location);
    }
    res.panic_issues = p;

    let mut a = analyzer.scan_arithmetic_overflow(content);
    for i in &mut a {
        i.location = format!("{}:{}", file_name, i.location);
    }
    res.arithmetic_issues = a;

    let tb: Vec<sanctifier_core::TruncationBoundsIssue> = analyzer
        .run_rule(content, "truncation_bounds")
        .into_iter()
        .map(|v| sanctifier_core::TruncationBoundsIssue {
            function_name: String::new(),
            kind: "truncation".to_string(),
            expression: String::new(),
            suggestion: v.suggestion.unwrap_or_default(),
            location: format!("{}:{}", file_name, v.location),
        })
        .collect();
    res.truncation_bounds_issues = tb;

    let mut custom = analyzer.analyze_custom_rules(content);
    for m in &mut custom {
        m.snippet = format!("{}:{}: {}", file_name, m.line, m.snippet);
    }
    res.custom_matches = custom;

    res.vuln_matches = vuln_db.scan(content, file_name);

    let mut e = analyzer.scan_events(content);
    for i in &mut e {
        i.location = format!("{}:{}", file_name, i.location);
    }
    res.event_issues = e;

    let mut r = analyzer.scan_unhandled_results(content);
    for i in &mut r {
        i.location = format!("{}:{}", file_name, i.location);
    }
    res.unhandled_results = r;

    // Scan for variable shadowing using the rule system
    let mut vs = analyzer.run_rule(content, "variable_shadowing");
    for v in &mut vs {
        v.location = format!("{}:{}", file_name, v.location);
    }
    res.variable_shadowing_violations = vs;

    let mut up = analyzer.analyze_upgrade_patterns(content);
    for f in &mut up.findings {
        f.location = format!("{}:{}", file_name, f.location);
    }
    res.upgrade_reports.push(up);

    // SMT invariant verification requires the z3 feature; leave empty when not available.
    res.smt_issues = vec![];

    let sep41_report = analyzer.verify_sep41_interface(content);
    if sep41_report.candidate {
        res.sep41_checked_contracts.push(file_name.to_string());
        for mut issue in sep41_report.issues {
            issue.location = format!("{}:{}", file_name, issue.location);
            res.sep41_issues.push(issue);
        }
    }

    res
}

// ── Timeout wrapper ──────────────────────────────────────────────────────────

pub(crate) fn run_with_timeout<F, R>(timeout: Option<Duration>, f: F) -> Option<R>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    match timeout {
        None => Some(f()),
        Some(dur) => {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(f());
            });
            rx.recv_timeout(dur).ok()
        }
    }
}

// ── File collection ──────────────────────────────────────────────────────────

pub(crate) fn collect_rs_files(dir: &Path, ignore_paths: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect_rs_files_inner(dir, ignore_paths, &mut out);
    out
}

fn collect_rs_files_inner(dir: &Path, ignore_paths: &[String], out: &mut Vec<PathBuf>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !ignore_paths.iter().any(|p| path.ends_with(p)) {
                collect_rs_files_inner(&path, ignore_paths, out);
            }
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

#[allow(dead_code)]
fn chrono_timestamp() -> String {
    let now = std::time::SystemTime::now();
    let secs = now
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{}", secs)
}

pub(crate) fn load_config(path: &Path) -> SanctifyConfig {
    let mut current = if path.is_file() {
        path.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        path.to_path_buf()
    };
    loop {
        let config_path = current.join(".sanctify.toml");
        if config_path.exists() {
            if let Ok(content) = fs::read_to_string(&config_path) {
                match toml::from_str(&content) {
                    Ok(config) => return config,
                    Err(e) => {
                        eprintln!(
                            "Error: Invalid configuration file at {}\n{}",
                            config_path.display(),
                            e
                        );
                        std::process::exit(1);
                    }
                }
            }
        }
        if !current.pop() {
            break;
        }
    }
    SanctifyConfig::default()
}

pub(crate) fn is_soroban_project(path: &Path) -> bool {
    if path.extension().and_then(|s| s.to_str()) == Some("rs") {
        return true;
    }
    let cargo_toml_path = if path.is_dir() {
        path.join("Cargo.toml")
    } else {
        path.to_path_buf()
    };
    cargo_toml_path.exists()
}

// ── Cache ────────────────────────────────────────────────────────────────────

#[allow(dead_code)]
fn sha256_hex(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    format!("{:x}", hasher.finalize())
}

// ── Path normalization ────────────────────────────────────────────────────────

/// Normalize a CLI path argument for the current OS.
///
/// On non-Windows platforms, backslash separators that users copy from Windows
/// paths (e.g. `tests\fixtures\contract.rs`) are silently converted to POSIX
/// forward-slash paths so that the rest of the pipeline can handle them
/// uniformly.  No conversion is needed on Windows because the OS accepts both
/// separator styles natively.
///
/// # Platform behaviour
/// | Platform | Input | Output |
/// |----------|-------|--------|
/// | Linux/macOS | `foo\bar\baz.rs` | `foo/bar/baz.rs` |
/// | Linux/macOS | `foo/bar/baz.rs` | `foo/bar/baz.rs` (unchanged) |
/// | Windows | any | unchanged (OS handles both) |
#[cfg(not(windows))]
pub(crate) fn normalize_cli_path(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    let sanitized = if s.contains('\\') {
        PathBuf::from(s.replace('\\', "/"))
    } else {
        p
    };

    // Prevent directory traversal escapes (security default)
    if sanitized
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        eprintln!("Warning: Path traversal detected. Falling back to current directory.");
        return PathBuf::from(".");
    }
    sanitized
}

#[cfg(windows)]
pub(crate) fn normalize_cli_path(p: PathBuf) -> PathBuf {
    // Prevent directory traversal escapes (security default)
    if p.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        eprintln!("Warning: Path traversal detected. Falling back to current directory.");
        return PathBuf::from(".");
    }
    p
}

#[cfg(test)]
mod path_normalization_tests {
    use super::normalize_cli_path;
    use std::path::PathBuf;

    #[test]
    #[cfg(not(windows))]
    fn unix_converts_backslashes_to_forward_slashes() {
        let result = normalize_cli_path(PathBuf::from("tests\\fixtures\\valid_contract.rs"));
        assert_eq!(result, PathBuf::from("tests/fixtures/valid_contract.rs"));
    }

    #[test]
    #[cfg(not(windows))]
    fn unix_passthrough_when_no_backslashes() {
        let p = PathBuf::from("tests/fixtures/valid_contract.rs");
        let result = normalize_cli_path(p.clone());
        assert_eq!(result, p);
    }

    #[test]
    #[cfg(not(windows))]
    fn unix_handles_mixed_separators() {
        let result = normalize_cli_path(PathBuf::from("tests\\fixtures/contract.rs"));
        assert_eq!(result, PathBuf::from("tests/fixtures/contract.rs"));
    }

    #[test]
    #[cfg(windows)]
    fn windows_path_is_returned_unchanged() {
        let p = PathBuf::from("tests\\fixtures\\valid_contract.rs");
        let result = normalize_cli_path(p.clone());
        assert_eq!(result, p);
    }
}
