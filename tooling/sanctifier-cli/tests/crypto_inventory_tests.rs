//! End-to-end tests for `sanctifier crypto-inventory`.

use assert_cmd::Command;
use jsonschema::{Draft, JSONSchema};
use predicates::prelude::*;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn manifest_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn fixture() -> PathBuf {
    manifest_dir().join("tests/fixtures/crypto_inventory")
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn command(path: &Path, format: &str) -> Command {
    let mut cmd = Command::cargo_bin("sanctifier").unwrap();
    cmd.arg("crypto-inventory")
        .arg(path)
        .args(["--format", format]);
    cmd
}

fn run_json(path: &Path, format: &str) -> Value {
    let out = command(path, format).assert().success();
    serde_json::from_slice(&out.get_output().stdout).expect("stdout is JSON")
}

/// Validate against the official CycloneDX 1.6 schema, offline.
fn assert_valid_cyclonedx(bom: &Value) {
    let dir = manifest_dir().join("tests/fixtures/cyclonedx");
    let mut options = JSONSchema::options();
    options.with_draft(Draft::Draft7);
    for file in ["spdx.schema.json", "jsf-0.82.schema.json"] {
        options.with_document(
            format!("http://cyclonedx.org/schema/{file}"),
            read_json(&dir.join(file)),
        );
    }
    let schema = read_json(&dir.join("bom-1.6.schema.json"));
    let compiled = options.compile(&schema).expect("schema compiles");
    let errors: Vec<String> = match compiled.validate(bom) {
        Ok(()) => Vec::new(),
        Err(errors) => errors
            .map(|e| format!("{}: {e}", e.instance_path))
            .collect(),
    };
    assert!(errors.is_empty(), "invalid CycloneDX: {errors:#?}");
}

fn component<'a>(bom: &'a Value, bom_ref: &str) -> &'a Value {
    bom["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["bom-ref"] == bom_ref)
        .unwrap_or_else(|| panic!("no component {bom_ref}"))
}

fn property_values<'a>(component: &'a Value, name: &str) -> Vec<&'a str> {
    component["properties"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["name"] == name)
        .map(|p| p["value"].as_str().unwrap())
        .collect()
}

#[test]
fn cyclonedx_output_is_schema_valid_and_classified() {
    let bom = run_json(&fixture(), "cyclonedx");
    assert_valid_cyclonedx(&bom);

    assert_eq!(bom["metadata"]["component"]["name"], "hybrid-vault");
    let status = "sanctifier:crypto:quantumStatus";
    let purpose = "sanctifier:crypto:purpose";

    let ed25519 = component(&bom, "algorithm/ed25519");
    assert_eq!(property_values(ed25519, status), ["vulnerable"]);
    assert_eq!(property_values(ed25519, purpose), ["auth"]);

    let ml_dsa = component(&bom, "algorithm/ml-dsa-65");
    assert_eq!(property_values(ml_dsa, status), ["safe"]);
    let props = &ml_dsa["cryptoProperties"]["algorithmProperties"];
    assert_eq!(props["nistQuantumSecurityLevel"], 3);

    let bn254 = component(&bom, "algorithm/bn254");
    assert_eq!(property_values(bn254, purpose), ["proof"]);
    assert!(property_values(component(&bom, "algorithm/bls12-381"), purpose).contains(&"auth"));

    let poseidon = component(&bom, "crate/soroban-poseidon");
    assert_eq!(property_values(poseidon, status), ["n/a"]);
}

/// The validator must be able to fail, or the schema tests prove nothing.
#[test]
#[should_panic(expected = "invalid CycloneDX")]
fn schema_check_rejects_a_bad_bom() {
    let mut bom = run_json(&fixture(), "cyclonedx");
    bom["components"][0]["cryptoProperties"]["assetType"] = "nonsense".into();
    assert_valid_cyclonedx(&bom);
}

#[test]
fn documented_example_is_current() {
    let path = manifest_dir().join("../../docs/examples/cbom.json");
    let mut expected = read_json(&path);
    assert_valid_cyclonedx(&expected);
    // A release bump alone must not make the example stale.
    let version = "/metadata/tools/components/0/version";
    let mut actual = run_json(&fixture(), "cyclonedx");
    *expected.pointer_mut(version).unwrap() = Value::Null;
    *actual.pointer_mut(version).unwrap() = Value::Null;
    assert_eq!(
        actual, expected,
        "regenerate with: sanctifier crypto-inventory \
         tooling/sanctifier-cli/tests/fixtures/crypto_inventory \
         --format cyclonedx > docs/examples/cbom.json"
    );
}

#[test]
fn test_code_and_dev_dependencies_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let call = "fn f(env: Env) { env.crypto().keccak256(&d); }";
    for file in [
        "src/lib.rs",
        "src/test.rs",
        "src/test/auth.rs",
        "tests/it.rs",
        "target/gen.rs",
    ] {
        let path = dir.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, call).unwrap();
    }
    let report = run_json(dir.path(), "json");
    assert_eq!(report["summary"]["calls"], 1);
    assert_eq!(report["calls"][0]["file"], "src/lib.rs");

    let fixture = run_json(&fixture(), "json");
    assert!(!fixture.to_string().contains("secp256k1"));
    assert!(!fixture.to_string().contains("ed25519-dalek"));
}

#[test]
fn contract_without_crypto_gives_an_empty_valid_bom() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("plain.rs");
    fs::write(&file, "pub fn add(a: u32, b: u32) -> u32 { a + b }").unwrap();

    let bom = run_json(&file, "cyclonedx");
    assert_valid_cyclonedx(&bom);
    assert_eq!(bom["components"].as_array().unwrap().len(), 0);
    command(&file, "text")
        .assert()
        .success()
        .stdout(predicate::str::contains("No cryptographic calls"));
}

#[test]
fn unparseable_file_fails_and_marks_the_bom_incomplete() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("good.rs"),
        "fn f(env: Env) { env.crypto().sha256(&d); }",
    )
    .unwrap();
    fs::write(dir.path().join("bad.rs"), "fn broken( {").unwrap();

    let out = command(dir.path(), "cyclonedx")
        .assert()
        .failure()
        .stderr(predicate::str::contains("bad.rs"));
    let bom: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_valid_cyclonedx(&bom);
    assert_eq!(bom["compositions"][0]["aggregate"], "incomplete");
    assert_eq!(bom["components"][0]["name"], "SHA-256");
}

#[test]
fn missing_path_is_an_error() {
    command(Path::new("no/such/contract"), "text")
        .assert()
        .failure()
        // The path itself may be wrapped across lines by the error renderer.
        .stderr(predicate::str::contains("expected a Rust source file"));
}
