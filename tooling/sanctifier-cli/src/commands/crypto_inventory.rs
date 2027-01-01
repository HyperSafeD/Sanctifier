//! `sanctifier crypto-inventory`: list the cryptography a contract relies on.
//!
//! The CycloneDX output is a CBOM (cryptographic bill of materials) in
//! CycloneDX 1.6 format. Output is deterministic: it carries no timestamp or
//! random serial number, so a committed CBOM only changes when the
//! cryptography (or its location) does.

use crate::commands::analyze::load_config;
use anyhow::{anyhow, bail, Context};
use clap::{Args, ValueEnum};
use sanctifier_core::crypto_inventory::{
    known_crate, scan_source, Algorithm, KnownCrate, Purpose, QuantumStatus,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Version of the `--format json` layout.
const SCHEMA_VERSION: &str = "1.0.0";

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
    /// CycloneDX 1.6 CBOM
    Cyclonedx,
}

#[derive(Args, Debug)]
pub struct CryptoInventoryArgs {
    /// Path to a Rust source file, Cargo.toml, contract directory or workspace
    #[arg(default_value = ".")]
    pub path: PathBuf,

    /// Output format
    #[arg(short, long, value_enum, default_value_t = OutputFormat::Text)]
    pub format: OutputFormat,
}

#[derive(Serialize)]
struct Call {
    file: String,
    line: usize,
    function: String,
    call: String,
    #[serde(rename = "algorithm", serialize_with = "algorithm_name")]
    algorithm: &'static Algorithm,
    purpose: Purpose,
    quantum_status: QuantumStatus,
}

fn algorithm_name<S: serde::Serializer>(a: &&'static Algorithm, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(a.name)
}

#[derive(Serialize)]
struct Dependency {
    manifest: String,
    #[serde(rename = "crate")]
    package: &'static str,
    /// Version requirement as written, or `workspace` when inherited.
    requirement: String,
    description: &'static str,
    purpose: Purpose,
    quantum_status: QuantumStatus,
}

#[derive(Serialize)]
struct Unparsed {
    file: String,
    error: String,
}

/// Everything found under one path, sorted by file and line.
struct Inventory {
    name: String,
    version: Option<String>,
    calls: Vec<Call>,
    dependencies: Vec<Dependency>,
    parse_errors: Vec<Unparsed>,
}

pub fn exec(args: CryptoInventoryArgs) -> anyhow::Result<()> {
    let inventory = Inventory::collect(&args.path)?;
    match args.format {
        OutputFormat::Text => print!("{}", inventory.to_text()),
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&inventory.to_json())?)
        }
        OutputFormat::Cyclonedx => {
            println!(
                "{}",
                serde_json::to_string_pretty(&inventory.to_cyclonedx())?
            )
        }
    }

    // Same contract as `analyze`: print what was found, but never let an
    // incomplete result pass as a complete one.
    if !inventory.parse_errors.is_empty() {
        let files: Vec<&str> = inventory
            .parse_errors
            .iter()
            .map(|e| e.file.as_str())
            .collect();
        bail!(
            "failed to parse {} file(s): {} — inventory is incomplete",
            files.len(),
            files.join(", ")
        );
    }
    Ok(())
}

impl Inventory {
    fn collect(path: &Path) -> anyhow::Result<Self> {
        let root = scan_root(path)?;
        let files = collect_files(&root, &load_config(&root).ignore_paths)?;
        if !files.iter().any(|f| !is_manifest(f)) {
            bail!("no Rust source files found under {}", root.display());
        }

        let (name, version) = subject(&root);
        let mut inventory = Inventory {
            name,
            version,
            calls: Vec::new(),
            dependencies: Vec::new(),
            parse_errors: Vec::new(),
        };
        for file in files {
            let label = relative_label(&root, &file);
            let content = fs::read_to_string(&file)
                .with_context(|| format!("failed to read {}", file.display()))?;
            let result = if is_manifest(&file) {
                inventory.add_manifest(&label, &content)
            } else {
                inventory.add_source(&label, &content)
            };
            if let Err(error) = result {
                inventory.parse_errors.push(Unparsed { file: label, error });
            }
        }
        Ok(inventory)
    }

    fn add_source(&mut self, label: &str, content: &str) -> Result<(), String> {
        for found in scan_source(content).map_err(|e| e.to_string())? {
            self.calls.push(Call {
                file: label.to_string(),
                line: found.line,
                function: found.function,
                call: found.call,
                algorithm: found.algorithm,
                purpose: found.purpose,
                quantum_status: found.algorithm.quantum,
            });
        }
        Ok(())
    }

    fn add_manifest(&mut self, label: &str, content: &str) -> Result<(), String> {
        let manifest: toml::Table = toml::from_str(content).map_err(|e| e.message().to_string())?;
        for (known, requirement) in crypto_dependencies(&manifest) {
            self.dependencies.push(Dependency {
                manifest: label.to_string(),
                package: known.name,
                requirement,
                description: known.description,
                purpose: known.purpose,
                quantum_status: known.quantum,
            });
        }
        Ok(())
    }

    fn count(&self, status: QuantumStatus) -> usize {
        self.calls
            .iter()
            .filter(|c| c.quantum_status == status)
            .count()
    }

    fn to_json(&self) -> Value {
        json!({
            "schema_version": SCHEMA_VERSION,
            "name": self.name,
            "summary": {
                "calls": self.calls.len(),
                "quantum_vulnerable": self.count(QuantumStatus::Vulnerable),
                "quantum_safe": self.count(QuantumStatus::Safe),
                "quantum_not_applicable": self.count(QuantumStatus::NotApplicable),
                "crates": self.dependencies.len(),
                "parse_errors": self.parse_errors.len(),
            },
            "calls": self.calls,
            "crates": self.dependencies,
            "parse_errors": self.parse_errors,
        })
    }

    fn to_text(&self) -> String {
        let mut out = format!("Cryptographic inventory: {}\n", self.name);
        if self.calls.is_empty() && self.dependencies.is_empty() {
            out.push_str("\nNo cryptographic calls or crates found.\n");
        }
        if !self.calls.is_empty() {
            let mut rows = vec![["ALGORITHM", "PURPOSE", "QUANTUM", "FUNCTION", "LOCATION"]
                .map(String::from)
                .to_vec()];
            rows.extend(self.calls.iter().map(|c| {
                vec![
                    c.algorithm.name.to_string(),
                    c.purpose.as_str().to_string(),
                    c.quantum_status.as_str().to_string(),
                    c.function.clone(),
                    format!("{}:{}", c.file, c.line),
                ]
            }));
            out.push_str(&table(&rows));
        }
        if !self.dependencies.is_empty() {
            let mut rows = vec![["CRATE", "PURPOSE", "QUANTUM", "VERSION", "MANIFEST"]
                .map(String::from)
                .to_vec()];
            rows.extend(self.dependencies.iter().map(|d| {
                vec![
                    d.package.to_string(),
                    d.purpose.as_str().to_string(),
                    d.quantum_status.as_str().to_string(),
                    d.requirement.clone(),
                    d.manifest.clone(),
                ]
            }));
            out.push_str(&table(&rows));
        }
        out.push_str(&format!(
            "\n{} call(s): {} quantum-vulnerable, {} quantum-safe, {} n/a. {} crypto crate(s).\n",
            self.calls.len(),
            self.count(QuantumStatus::Vulnerable),
            self.count(QuantumStatus::Safe),
            self.count(QuantumStatus::NotApplicable),
            self.dependencies.len(),
        ));
        out
    }

    fn to_cyclonedx(&self) -> Value {
        const ROOT_REF: &str = "subject";

        let mut by_algorithm: BTreeMap<&str, Vec<&Call>> = BTreeMap::new();
        for call in &self.calls {
            by_algorithm
                .entry(call.algorithm.id)
                .or_default()
                .push(call);
        }
        let mut by_crate: BTreeMap<&str, Vec<&Dependency>> = BTreeMap::new();
        for dependency in &self.dependencies {
            by_crate
                .entry(dependency.package)
                .or_default()
                .push(dependency);
        }

        let components: Vec<Value> = by_algorithm
            .values()
            .map(|calls| algorithm_component(calls))
            .chain(by_crate.values().map(|uses| crate_component(uses)))
            .collect();
        let refs: Vec<&Value> = components.iter().map(|c| &c["bom-ref"]).collect();

        let mut subject = json!({
            "type": "application",
            "bom-ref": ROOT_REF,
            "name": self.name,
        });
        if let Some(version) = &self.version {
            subject["version"] = json!(version);
        }

        let mut bom = json!({
            "$schema": "http://cyclonedx.org/schema/bom-1.6.schema.json",
            "bomFormat": "CycloneDX",
            "specVersion": "1.6",
            "version": 1,
            "metadata": {
                "lifecycles": [{ "phase": "pre-build" }],
                "tools": {
                    "components": [{
                        "type": "application",
                        "name": "sanctifier",
                        "version": env!("CARGO_PKG_VERSION"),
                    }]
                },
                "component": subject,
            },
            "dependencies": [{ "ref": ROOT_REF, "dependsOn": refs }],
            "components": components,
        });
        if !self.parse_errors.is_empty() {
            bom["compositions"] = json!([{
                "aggregate": "incomplete",
                "assemblies": [ROOT_REF],
            }]);
        }
        bom
    }
}

// ── CycloneDX components ──────────────────────────────────────────────────────

/// Purposes come from call context, so one algorithm can have several.
fn properties(quantum: QuantumStatus, purposes: impl Iterator<Item = Purpose>) -> Vec<Value> {
    let mut out = vec![json!({
        "name": "sanctifier:crypto:quantumStatus",
        "value": quantum.as_str(),
    })];
    let purposes: BTreeSet<Purpose> = purposes.collect();
    out.extend(
        purposes
            .iter()
            .map(|p| json!({ "name": "sanctifier:crypto:purpose", "value": p.as_str() })),
    );
    out
}

fn algorithm_component(calls: &[&Call]) -> Value {
    let algorithm = calls[0].algorithm;
    let mut props = json!({
        "primitive": algorithm.primitive,
        "cryptoFunctions": [algorithm.function],
    });
    if let Some(parameter_set) = algorithm.parameter_set {
        props["parameterSetIdentifier"] = json!(parameter_set);
    }
    if let Some(curve) = algorithm.curve {
        props["curve"] = json!(curve);
    }
    if let Some(bits) = algorithm.classical_bits {
        props["classicalSecurityLevel"] = json!(bits);
    }
    if let Some(level) = algorithm.nist_level {
        props["nistQuantumSecurityLevel"] = json!(level);
    }

    let occurrences: Vec<Value> = calls
        .iter()
        .map(|c| {
            json!({
                "location": c.file,
                "line": c.line,
                "symbol": c.call,
                "additionalContext": format!("{} in {}", c.purpose.as_str(), c.function),
            })
        })
        .collect();

    json!({
        "type": "cryptographic-asset",
        "bom-ref": format!("algorithm/{}", algorithm.id),
        "name": algorithm.name,
        "cryptoProperties": {
            "assetType": "algorithm",
            "algorithmProperties": props,
        },
        "evidence": { "occurrences": occurrences },
        "properties": properties(algorithm.quantum, calls.iter().map(|c| c.purpose)),
    })
}

fn crate_component(uses: &[&Dependency]) -> Value {
    let first = uses[0];
    let occurrences: Vec<Value> = uses
        .iter()
        .map(|d| {
            json!({
                "location": d.manifest,
                "additionalContext": format!("version requirement: {}", d.requirement),
            })
        })
        .collect();

    // A manifest states a requirement, not the resolved version, so neither
    // `version` nor a versioned purl would be truthful here.
    json!({
        "type": "library",
        "bom-ref": format!("crate/{}", first.package),
        "name": first.package,
        "description": first.description,
        "purl": format!("pkg:cargo/{}", first.package),
        "evidence": { "occurrences": occurrences },
        "properties": properties(first.quantum_status, uses.iter().map(|d| d.purpose)),
    })
}

// ── Manifests ─────────────────────────────────────────────────────────────────

/// Known crypto crates in `[dependencies]`, including target-specific tables.
/// Dev and build dependencies never reach the deployed contract.
fn crypto_dependencies(manifest: &toml::Table) -> Vec<(&'static KnownCrate, String)> {
    let targets = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|t| t.values())
        .filter_map(|t| t.get("dependencies"));

    manifest
        .get("dependencies")
        .into_iter()
        .chain(targets)
        .filter_map(toml::Value::as_table)
        .flatten()
        .filter_map(|(key, spec)| {
            // `alias = { package = "real-name" }`
            let package = spec.get("package").and_then(toml::Value::as_str);
            let known = known_crate(package.unwrap_or(key))?;
            let inherited = spec.get("workspace").and_then(toml::Value::as_bool) == Some(true);
            let requirement = if inherited {
                "workspace"
            } else {
                spec.as_str()
                    .or_else(|| spec.get("version").and_then(toml::Value::as_str))
                    .unwrap_or("unspecified")
            };
            Some((known, requirement.to_string()))
        })
        .collect()
}

/// Name and version of what is being inventoried: the Cargo package when there
/// is one, otherwise the file or directory name.
fn subject(root: &Path) -> (String, Option<String>) {
    let package = fs::read_to_string(root.join("Cargo.toml"))
        .ok()
        .and_then(|content| toml::from_str::<toml::Table>(&content).ok())
        .and_then(|mut manifest| manifest.remove("package"));
    let field = |name: &str| Some(package.as_ref()?.get(name)?.as_str()?.to_string());

    let name = field("name").or_else(|| {
        let absolute = root.canonicalize().ok()?;
        Some(absolute.file_name()?.to_string_lossy().into_owned())
    });
    (
        name.unwrap_or_else(|| "contract".to_string()),
        field("version"),
    )
}

// ── Files ─────────────────────────────────────────────────────────────────────

fn is_manifest(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "Cargo.toml")
}

fn scan_root(path: &Path) -> anyhow::Result<PathBuf> {
    if path.is_dir() || (path.is_file() && path.extension().is_some_and(|e| e == "rs")) {
        return Ok(path.to_path_buf());
    }
    if path.is_file() && is_manifest(path) {
        return Ok(match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        });
    }
    Err(anyhow!(
        "expected a Rust source file, Cargo.toml, or directory, got {}",
        path.display()
    ))
}

/// Rust sources and manifests under `root`, in a stable order.
///
/// Test and bench code is left out by its conventional location, because the
/// `#[cfg(test)]` that guards `mod test;` is in a different file. A path the
/// user names directly is always scanned.
fn collect_files(root: &Path, ignore_paths: &[String]) -> anyhow::Result<Vec<PathBuf>> {
    let keep = |entry: &walkdir::DirEntry| {
        if entry.depth() == 0 {
            return true;
        }
        let name = entry.file_name().to_string_lossy();
        if entry.file_type().is_dir() {
            !matches!(&*name, "test" | "tests" | "benches")
                && !ignore_paths.iter().any(|ignored| name.contains(ignored))
        } else {
            !matches!(&*name, "test.rs" | "tests.rs")
        }
    };

    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(keep)
    {
        let entry = entry.with_context(|| format!("failed to scan {}", root.display()))?;
        let path = entry.path();
        if entry.file_type().is_file()
            && (is_manifest(path) || path.extension().is_some_and(|e| e == "rs"))
        {
            files.push(path.to_path_buf());
        }
    }
    // A file given directly may be a symlink, which the walk does not follow.
    if files.is_empty() && root.is_file() {
        files.push(root.to_path_buf());
    }
    Ok(files)
}

/// Path relative to the scan root with `/` separators, so that output does not
/// depend on the machine or platform.
fn relative_label(root: &Path, file: &Path) -> String {
    let relative = match file.strip_prefix(root) {
        Ok(r) if !r.as_os_str().is_empty() => r,
        _ => Path::new(file.file_name().unwrap_or(file.as_os_str())),
    };
    relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Left-aligned columns with a blank line above.
fn table(rows: &[Vec<String>]) -> String {
    let widths: Vec<usize> = (0..rows[0].len())
        .map(|i| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0))
        .collect();
    let mut out = String::from("\n");
    for row in rows {
        let line: Vec<String> = row
            .iter()
            .zip(&widths)
            .map(|(cell, width)| format!("{cell:<width$}"))
            .collect();
        out.push_str(line.join("  ").trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deps(manifest: &str) -> Vec<(&'static str, String)> {
        crypto_dependencies(&toml::from_str(manifest).expect("valid TOML"))
            .into_iter()
            .map(|(known, requirement)| (known.name, requirement))
            .collect()
    }

    #[test]
    fn reads_every_dependency_spelling() {
        let got = deps(
            r#"
            [dependencies]
            serde = "1"
            sha2 = "0.10"
            k256 = { version = "0.13", default-features = false }
            groth = { package = "ark-groth16", version = "0.5" }
            soroban-poseidon = { workspace = true }
            sha3 = { git = "https://example.com/sha3" }

            [target.'cfg(target_family = "wasm")'.dependencies]
            p256 = "0.13"
            "#,
        );
        for expected in [
            ("sha2", "0.10"),
            ("k256", "0.13"),
            ("ark-groth16", "0.5"),
            ("soroban-poseidon", "workspace"),
            ("sha3", "unspecified"),
            ("p256", "0.13"),
        ] {
            assert!(
                got.contains(&(expected.0, expected.1.to_string())),
                "missing {expected:?} in {got:?}"
            );
        }
        assert_eq!(got.len(), 6);
    }

    #[test]
    fn ignores_dev_and_build_dependencies() {
        assert!(
            deps("[dev-dependencies]\nk256 = \"0.13\"\n[build-dependencies]\nsha2 = \"0.10\"")
                .is_empty()
        );
    }

    #[test]
    fn labels_are_relative_to_the_scan_root() {
        let root = Path::new("/work/vault");
        assert_eq!(
            relative_label(root, Path::new("/work/vault/src/lib.rs")),
            "src/lib.rs"
        );
        let file = Path::new("/work/vault/src/lib.rs");
        assert_eq!(relative_label(file, file), "lib.rs");
    }
}
