//! Canonical finding codes emitted by Sanctifier analysis passes.
//!
//! Each constant (`S…`, `Z…`, `PQ…`) maps to a single diagnostic category.
//! Call `all_finding_codes()` to retrieve the full catalogue at runtime.

use serde::{Deserialize, Serialize};

/// Severity level for findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub enum FindingSeverity {
    /// Critical severity - immediate security risk
    Critical,
    /// High severity - significant security concern
    High,
    /// Medium severity - potential issue
    #[default]
    Medium,
    /// Low severity - minor concern
    Low,
    /// Informational - no immediate risk
    Info,
}

impl<'de> Deserialize<'de> for FindingSeverity {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_ascii_lowercase().as_str() {
            "critical" => Ok(Self::Critical),
            "high" => Ok(Self::High),
            "medium" => Ok(Self::Medium),
            "low" => Ok(Self::Low),
            "info" | "informational" => Ok(Self::Info),
            other => Err(serde::de::Error::custom(format!(
                "invalid severity `{other}`: expected one of critical, high, medium, low, info"
            ))),
        }
    }
}

/// Analysis timed out for a file (see `--timeout`).
pub const ANALYSIS_TIMEOUT: &str = "S000";
/// Missing authentication guard in a privileged function.
pub const AUTH_GAP: &str = "S001";
/// `panic!` / `unwrap` / `expect` usage that may abort.
pub const PANIC_USAGE: &str = "S002";
/// Unchecked arithmetic with overflow / underflow risk.
pub const ARITHMETIC_OVERFLOW: &str = "S003";
/// Ledger entry size exceeds or approaches the configured limit.
pub const LEDGER_SIZE_RISK: &str = "S004";
/// Potential storage-key collision across data paths.
pub const STORAGE_COLLISION: &str = "S005";
/// Potentially unsafe language / runtime pattern.
pub const UNSAFE_PATTERN: &str = "S006";
/// User-defined custom rule matched contract source.
pub const CUSTOM_RULE_MATCH: &str = "S007";
/// Inconsistent topic counts or sub-optimal gas patterns in events.
pub const EVENT_INCONSISTENCY: &str = "S008";
/// A `Result` return value is not consumed or handled.
pub const UNHANDLED_RESULT: &str = "S009";
/// Potential security risk in contract upgrade / admin mechanisms.
pub const UPGRADE_RISK: &str = "S010";
/// Z3 proved a mathematical invariant violation.
pub const SMT_INVARIANT_VIOLATION: &str = "S011";
/// SEP-41 token interface deviation.
pub const SEP41_INTERFACE_DEVIATION: &str = "S012";
/// Reentrancy vulnerability detected (state mutation before external call without guard).
pub const REENTRANCY: &str = "S013";
/// Potential administrative centralisation or insecure override.
pub const ADMIN_TRUST_RISK: &str = "S014";
/// Hardcoded secret key or sensitive mnemonic in contract source.
pub const HARDCODED_SECRET_KEY: &str = "S015";
/// Integer truncation (cast) or unchecked slice/array indexing.
pub const TRUNCATION_BOUNDS: &str = "S016";
/// contractimport signature does not match actual implemented workspace source.
pub const CONTRACTIMPORT_MISMATCH: &str = "S017";
/// Use of PRNG without proper seeding in state-critical code.
pub const UNSAFE_PRNG: &str = "S018";
/// Unchecked return value from external Soroban cross-contract call.
pub const UNCHECKED_EXTERNAL_CALL: &str = "S019";
/// Missing event emission for privileged state changes.
pub const MISSING_STATE_EVENT: &str = "S020";
/// Per-user or large dataset stored in Instance storage instead of Persistent.
pub const INSTANCE_STORAGE_MISUSE: &str = "S021";
/// Raw `invoke_contract` call without `try_invoke_contract` error handling.
pub const RAW_INVOKE_CONTRACT: &str = "S022";
/// `#[test]` function that never references a `ContractClient`, bypassing the host-function boundary.
pub const SHALLOW_TEST: &str = "S023";
/// transfer_from-style function consumes 'from' balance without allowance check.
pub const TRANSFER_FROM_NO_ALLOWANCE: &str = "S024";
/// Missing extend_ttl call on written storage entry.
pub const MISSING_TTL_BUMP: &str = "S025";
/// Taint propagation from untrusted source to sensitive sink.
pub const TAINT_PROPAGATION: &str = "S026";
/// Static reentrancy detected.
pub const STATIC_REENTRANCY: &str = "S027";
/// Deprecated Soroban SDK usage.
pub const DEPRECATED_SDK_USAGE: &str = "S028";
/// Block timestamp used for randomness.
pub const TIMESTAMP_RANDOMNESS: &str = "S029";
/// Function with multiple Address parameters uses require_auth instead of require_auth_for_args.
pub const REQUIRE_AUTH_FOR_ARGS: &str = "S030";
/// Unbounded loop deriving from user input.
pub const GAS_EXHAUSTION_RISK: &str = "S031";

/// Missing nullifier check in ZK circuit / contract verification.
pub const ZK_MISSING_NULLIFIER: &str = "Z001";
/// Insecure randomness in ZK proof generation.
pub const ZK_INSECURE_RANDOMNESS: &str = "Z002";
/// Missing public-input binding in ZK proof.
pub const ZK_MISSING_PUBLIC_INPUT_BINDING: &str = "Z003";
/// Hardcoded trusted setup parameters in ZK verification.
pub const ZK_HARDCODED_TRUSTED_SETUP: &str = "Z004";
/// Missing verifying-key integrity check.
pub const ZK_MISSING_VK_INTEGRITY_CHECK: &str = "Z005";
/// Unprotected verifying-key rotation function.
pub const ZK_UNPROTECTED_VK_ROTATION: &str = "Z010";
/// Missing Merkle tree inclusion proof.
pub const ZK_MISSING_MERKLE_INCLUSION: &str = "Z014";

// ── Post-quantum (ML-DSA, Protocol 30) rules, docs/rules/pq.md (#2258) ───────
pub const PQ_CLASSICAL_ONLY_AUTHORITY: &str = "PQ001";
pub const PQ_ML_DSA_REPLAY: &str = "PQ002";
pub const PQ_KEY_ROTATION: &str = "PQ003";
pub const PQ_SIGNATURE_DOWNGRADE: &str = "PQ004";
pub const PQ_BN254_ONLY_GUARD: &str = "PQ005";
pub const PQ_ML_DSA_SIZE_MISMATCH: &str = "PQ006";

/// A single finding-code entry with machine-readable code, category, and
/// human-readable description.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct FindingCode {
    /// Short code such as `"S001"`.
    pub code: &'static str,
    /// Broad category (e.g. `"authentication"`).
    pub category: &'static str,
    /// One-line description of the finding.
    pub description: &'static str,
    /// Short human-readable title.
    pub title: &'static str,
    /// Severity level of the finding.
    pub severity: FindingSeverity,
    /// Remediation guidance.
    pub remediation: &'static str,
    /// URL to documentation.
    pub doc_url: &'static str,
}

impl FindingCode {
    /// Format a short, self-contained diagnostic message suitable for terminal or log output.
    pub fn format_diagnostic(&self) -> String {
        format!(
            "[{}] {} ({:?})\n  {}\n  Remediation: {}\n  More info: {}",
            self.code, self.title, self.severity, self.description, self.remediation, self.doc_url,
        )
    }
}

/// Look up a single [`FindingCode`] by its code string (e.g. `"S001"`).
/// Returns `None` if the code is not recognised.
pub fn lookup_finding_code(code: &str) -> Option<FindingCode> {
    all_finding_codes().into_iter().find(|c| c.code == code)
}

/// Map a rule name (as emitted in `RuleViolation::rule_name`) to its
/// canonical finding code. Rules without a published code return `None`.
pub fn code_for_rule_name(rule_name: &str) -> Option<&'static str> {
    match rule_name {
        "auth_gap" => Some(AUTH_GAP),
        "panic_detection" => Some(PANIC_USAGE),
        "arithmetic_overflow" => Some(ARITHMETIC_OVERFLOW),
        "ledger_size" => Some(LEDGER_SIZE_RISK),
        "unhandled_result" => Some(UNHANDLED_RESULT),
        "reentrancy" => Some(REENTRANCY),
        "truncation_bounds" => Some(TRUNCATION_BOUNDS),
        "unsafe_prng" => Some(UNSAFE_PRNG),
        "unchecked_external_call" => Some(UNCHECKED_EXTERNAL_CALL),
        "missing_state_event" => Some(MISSING_STATE_EVENT),
        "instance_storage_misuse" => Some(INSTANCE_STORAGE_MISUSE),
        "raw_invoke_contract" => Some(RAW_INVOKE_CONTRACT),
        "shallow_test" => Some(SHALLOW_TEST),
        "transfer_from_no_allowance" => Some(TRANSFER_FROM_NO_ALLOWANCE),
        "missing_ttl_bump" => Some(MISSING_TTL_BUMP),
        "taint_propagation" => Some(TAINT_PROPAGATION),
        "static_reentrancy" => Some(STATIC_REENTRANCY),
        "deprecated_sdk_usage" => Some(DEPRECATED_SDK_USAGE),
        "timestamp_randomness" => Some(TIMESTAMP_RANDOMNESS),
        "require_auth_for_args" => Some(REQUIRE_AUTH_FOR_ARGS),
        "gas_exhaustion_risk" => Some(GAS_EXHAUSTION_RISK),
        "zk_double_spend_risk" => Some(ZK_MISSING_NULLIFIER),
        "missing_public_input_binding" => Some(ZK_MISSING_PUBLIC_INPUT_BINDING),
        "hardcoded_trusted_setup" => Some(ZK_HARDCODED_TRUSTED_SETUP),
        "missing_vk_integrity_check" => Some(ZK_MISSING_VK_INTEGRITY_CHECK),
        "unprotected_vk_rotation" => Some(ZK_UNPROTECTED_VK_ROTATION),
        "arkworks_circuit_missing_range_check" | "z007_under_constrained_inputs" => {
            Some(ZK_MISSING_MERKLE_INCLUSION)
        }
        "pq_classical_only_authority" => Some(PQ_CLASSICAL_ONLY_AUTHORITY),
        "pq_ml_dsa_replay" => Some(PQ_ML_DSA_REPLAY),
        "pq_key_rotation" => Some(PQ_KEY_ROTATION),
        "pq_signature_downgrade" => Some(PQ_SIGNATURE_DOWNGRADE),
        "pq_bn254_only_guard" => Some(PQ_BN254_ONLY_GUARD),
        "pq_ml_dsa_size_mismatch" => Some(PQ_ML_DSA_SIZE_MISMATCH),
        _ => None,
    }
}

/// Returns every finding code known to this version of Sanctifier.
pub fn all_finding_codes() -> Vec<FindingCode> {
    vec![
        FindingCode {
            code: ANALYSIS_TIMEOUT,
            category: "timeout",
            description: "Analysis of a file was aborted because it exceeded the per-file timeout",
            title: "Analysis Timeout",
            severity: FindingSeverity::Info,
            remediation: "Increase the per-file timeout with --timeout or split the file into smaller modules",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: AUTH_GAP,
            category: "authentication",
            description: "Missing authentication guard in a privileged state-changing or external-call function",
            title: "Missing Authorization Guard",
            severity: FindingSeverity::Critical,
            remediation: "Add require_auth or require_auth_for_args before any state mutation or privileged operation",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: PANIC_USAGE,
            category: "panic_handling",
            description: "panic!/unwrap/expect usage that may cause runtime aborts",
            title: "Panic Usage",
            severity: FindingSeverity::Medium,
            remediation: "Replace panic!/unwrap/expect with proper error handling using Result and try_invoke_contract",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: ARITHMETIC_OVERFLOW,
            category: "arithmetic",
            description: "Unchecked arithmetic operation with overflow/underflow risk",
            title: "Unchecked Arithmetic",
            severity: FindingSeverity::Medium,
            remediation: "Use checked_add/checked_sub/checked_mul/checked_div/checked_rem or saturating variants to handle overflow/underflow safely",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: LEDGER_SIZE_RISK,
            category: "storage_limits",
            description: "Ledger entry size is exceeding or approaching configured threshold",
            title: "Ledger Entry Size Risk",
            severity: FindingSeverity::Medium,
            remediation: "Reduce the size of #[contracttype] structs/enums, split data across multiple keys, or raise the ledger_limit in .sanctify.toml",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: STORAGE_COLLISION,
            category: "storage_keys",
            description: "Potential storage key collision across contract data paths",
            title: "Storage Key Collision",
            severity: FindingSeverity::Medium,
            remediation: "Use unique prefixes per data domain (e.g. Symbol::new vs symbol_short!) and avoid reusing the same storage key for different data types",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: UNSAFE_PATTERN,
            category: "unsafe_patterns",
            description: "Potentially unsafe language/runtime pattern was detected",
            title: "Unsafe Pattern",
            severity: FindingSeverity::Medium,
            remediation: "Review the flagged pattern and replace with the suggested safe alternative or add explicit safety checks",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: CUSTOM_RULE_MATCH,
            category: "custom_rule",
            description: "User-defined rule matched contract source",
            title: "Custom Rule Match",
            severity: FindingSeverity::Info,
            remediation: "Review the matched pattern and address the issue according to your project's security policy",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: EVENT_INCONSISTENCY,
            category: "events",
            description: "Inconsistent topic counts or sub-optimal gas patterns in events",
            title: "Event Inconsistency",
            severity: FindingSeverity::Low,
            remediation: "Ensure all event topics follow a consistent pattern and use the optimal number of topics for gas efficiency",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: UNHANDLED_RESULT,
            category: "logic",
            description: "A function call returns a Result that is not consumed or handled",
            title: "Unhandled Result",
            severity: FindingSeverity::Medium,
            remediation: "Handle the Result with match, if let, or use the ? operator to propagate errors instead of discarding them",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: UPGRADE_RISK,
            category: "upgrades",
            description: "Potential security risk in contract upgrade or admin mechanisms",
            title: "Upgrade Risk",
            severity: FindingSeverity::Medium,
            remediation: "Implement timelock delays, multi-signature governance, and require_auth checks on all upgrade paths",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: SMT_INVARIANT_VIOLATION,
            category: "formal_verification",
            description: "Formal verification (Z3) proved a mathematical violation of an invariant",
            title: "SMT Invariant Violation",
            severity: FindingSeverity::High,
            remediation: "Fix the mathematical invariant violation identified by Z3 — review the counterexample trace and correct the contract logic",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: SEP41_INTERFACE_DEVIATION,
            category: "token_interface",
            description: "SEP-41 token interface compatibility or authorization deviation",
            title: "SEP-41 Interface Deviation",
            severity: FindingSeverity::Medium,
            remediation: "Align your token contract with the SEP-41 standard; ensure all required functions, parameters, and auth patterns match the specification",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: REENTRANCY,
            category: "reentrancy",
            description: "State mutation before external call without a reentrancy guard",
            title: "Reentrancy",
            severity: FindingSeverity::Critical,
            remediation: "Apply checks-effects-interactions pattern: move all state mutations before external calls, or add a reentrancy guard mutex",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: ADMIN_TRUST_RISK,
            category: "centralization",
            description: "Excessive administrative control or insecure credential management",
            title: "Admin Trust Risk",
            severity: FindingSeverity::Medium,
            remediation: "Decentralize admin keys, use multi-sig or timelock contracts, and rotate credentials regularly",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: HARDCODED_SECRET_KEY,
            category: "secrets",
            description: "Hardcoded secret key or sensitive mnemonic in contract source",
            title: "Hardcoded Secret Key",
            severity: FindingSeverity::Critical,
            remediation: "Remove the secret from source code immediately. Use environment variables, encrypted vaults, or secret management services instead",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: TRUNCATION_BOUNDS,
            category: "truncation_bounds",
            description: "Integer truncation cast or unchecked array/slice indexing",
            title: "Truncation / Bounds Risk",
            severity: FindingSeverity::Medium,
            remediation: "Use try_from().unwrap() or checked conversion for integer casts, and verify array/slice indices before access",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: CONTRACTIMPORT_MISMATCH,
            category: "integration",
            description: "contractimport signature does not match actual implemented workspace source",
            title: "ContractImport Mismatch",
            severity: FindingSeverity::High,
            remediation: "Ensure the #[contractimport] signature matches the actual contract implementation — update the import or fix the implementation",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: UNSAFE_PRNG,
            category: "randomness",
            description: "Use of PRNG without proper seeding in state-critical code that could lead to predictable randomness",
            title: "Unsafe PRNG Usage",
            severity: FindingSeverity::Medium,
            remediation: "Always seed env.prng() with a fresh entropy source (e.g. env.prng().seed_from_env()) before generating random values in state-critical code",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/unsafe-prng.md",
        },
        FindingCode {
            code: UNCHECKED_EXTERNAL_CALL,
            category: "external_calls",
            description: "Result from cross-contract call is not checked, which may leave state inconsistent",
            title: "Unchecked External Call",
            severity: FindingSeverity::Medium,
            remediation: "Check the return value of cross-contract calls using try_invoke_contract and handle both success and error cases explicitly",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: MISSING_STATE_EVENT,
            category: "events",
            description: "Privileged state change (admin, pause, upgrade) without event emission breaks off-chain data integrity",
            title: "Missing State Event",
            severity: FindingSeverity::Medium,
            remediation: "Emit an event for every privileged state change so off-chain indexers and monitors can track contract activity",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: INSTANCE_STORAGE_MISUSE,
            category: "storage_type",
            description: "Per-user or large dataset stored in Instance storage instead of Persistent, causing ledger entry bloat",
            title: "Instance Storage Misuse",
            severity: FindingSeverity::Medium,
            remediation: "Move per-user data to persistent() storage tier; use instance() only for contract-global configuration data",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: RAW_INVOKE_CONTRACT,
            category: "error_handling",
            description: "Cross-contract call via `invoke_contract` panics on callee failure; use `try_invoke_contract` with explicit Result handling",
            title: "Raw Invoke Contract",
            severity: FindingSeverity::Medium,
            remediation: "Replace invoke_contract with try_invoke_contract and handle the Result to gracefully recover from callee failures",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: SHALLOW_TEST,
            category: "test_quality",
            description: "#[test] function never references a ContractClient, bypassing serialization and auth paths exercised by the Soroban host-function boundary",
            title: "Shallow Test Detection",
            severity: FindingSeverity::Low,
            remediation: "Test contract interactions through generated ContractClient to exercise host function boundaries and authentication logic",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/shallow-test.md",
        },
        FindingCode {
            code: TRANSFER_FROM_NO_ALLOWANCE,
            category: "token_safety",
            description: "transfer_from-style function moves 'from' balance without checking or decrementing the spender's allowance, allowing any caller to drain any account",
            title: "Transfer-From Without Allowance",
            severity: FindingSeverity::Critical,
            remediation: "Read and verify the allowance for (from, spender) before decrementing 'from' balance; decrement the allowance atomically with the transfer",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/transfer-from-no-allowance.md",
        },
        FindingCode {
            code: MISSING_TTL_BUMP,
            category: "storage_ttl",
            description: "Persistent or Temporary storage entry written without a corresponding extend_ttl call — entry may silently expire",
            title: "Missing TTL Bump",
            severity: FindingSeverity::Medium,
            remediation: "After writing to persistent() or temporary() storage, call extend_ttl with appropriate low and high ledger thresholds",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/missing-ttl-bump.md",
        },
        FindingCode {
            code: TAINT_PROPAGATION,
            category: "taint_analysis",
            description: "User-controlled data (tainted source) reaches a sensitive sink without sanitisation, including through tuple/struct destructures",
            title: "Taint Propagation",
            severity: FindingSeverity::High,
            remediation: "Sanitize user-controlled input before it reaches sensitive sinks; validate, bound-check, or transform the data at the taint boundary",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: STATIC_REENTRANCY,
            category: "reentrancy",
            description: "External contract call precedes a storage mutation without a reentrancy guard — classic checks-effects-interactions violation",
            title: "Static Reentrancy",
            severity: FindingSeverity::Medium,
            remediation: "Reorder operations to follow the checks-effects-interactions pattern, or add a reentrancy guard before the external call",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/static-reentrancy.md",
        },
        FindingCode {
            code: DEPRECATED_SDK_USAGE,
            category: "sdk_migration",
            description: "Usage of a storage or deployment API removed or renamed in Soroban SDK v22 — bump(), RawVal, and deployer().deploy() must be migrated",
            title: "Deprecated SDK Usage",
            severity: FindingSeverity::High,
            remediation: "Migrate bump() to extend_ttl(), replace RawVal with Val, and use new deploy patterns from the Environment",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/error-codes.md",
        },
        FindingCode {
            code: TIMESTAMP_RANDOMNESS,
            category: "randomness",
            description: "Block timestamp (env.ledger().timestamp()) used as entropy for randomness — validators can manipulate timestamps within bounds",
            title: "Timestamp Used as Randomness",
            severity: FindingSeverity::High,
            remediation: "Never use env.ledger().timestamp() as a sole source of randomness. Use a VRF oracle or combine multiple unpredictable entropy sources",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/timestamp-randomness.md",
        },
        FindingCode {
            code: REQUIRE_AUTH_FOR_ARGS,
            category: "authentication",
            description: "Function with multiple Address parameters uses require_auth instead of require_auth_for_args, enabling replay/scope-confusion attacks on multi-arg admin operations",
            title: "Missing require_auth_for_args",
            severity: FindingSeverity::High,
            remediation: "Replace require_auth() with require_auth_for_args() to bind authorization to the exact call payload, preventing replay attacks across different argument combinations",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/require-auth-for-args.md",
        },
        FindingCode {
            code: GAS_EXHAUSTION_RISK,
            category: "gas_limits",
            description: "Loop bound or iteration count derives from an unbounded user-controlled parameter, which can exhaust the transaction's gas budget and cause an out-of-gas revert",
            title: "Gas Exhaustion Risk",
            severity: FindingSeverity::Medium,
            remediation: "Cap the iteration count with a fixed maximum (e.g. .take(MAX_ITEMS) or an explicit length check before the loop) so the gas cost cannot scale unbounded with caller-supplied input",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/gas-exhaustion-risk.md",
        },
        FindingCode {
            code: ZK_MISSING_PUBLIC_INPUT_BINDING,
            category: "zk-proof-integrity",
            description: "Security-relevant runtime values (recipient, amount, caller) are used after proof verification but are not among the public inputs passed to the verifier, allowing a valid proof to be paired with attacker-chosen inputs",
            title: "Missing Public-Input Binding (Proof Malleability)",
            severity: FindingSeverity::Critical,
            remediation: "Include every security-relevant value in the public-input vector passed to the verifier (hashing addresses into a field element where needed) so the circuit commits to the transaction context",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/Z003.md",
        },
        FindingCode {
            code: ZK_HARDCODED_TRUSTED_SETUP,
            category: "zk-trusted-setup",
            description: "Verifying-key or trusted-setup material is hardcoded in contract source with no adjacent reference to a publicly auditable ceremony transcript or attestation",
            title: "Unverified Trusted-Setup Parameters (Toxic Waste)",
            severity: FindingSeverity::Critical,
            remediation: "Document the ceremony provenance immediately above the constant with a `// ceremony:` comment naming the transcript, its hash, and a public URL, or load the key from governance-controlled storage",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/Z004.md",
        },
        FindingCode {
            code: ZK_MISSING_VK_INTEGRITY_CHECK,
            category: "zk-trusted-setup",
            description: "A verifying key read from mutable contract storage is passed to the verifier without first being checked against a known-good hash or signature",
            title: "Missing Verifying-Key Integrity Check",
            severity: FindingSeverity::High,
            remediation: "Hash the storage-loaded verifying key and assert it equals a reference hash committed at deployment before using it to verify any proof",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/Z005.md",
        },
        FindingCode {
            code: ZK_UNPROTECTED_VK_ROTATION,
            category: "zk-access-control",
            description: "A public function writes a verifying key to storage without a preceding require_auth/admin check, letting any caller replace the trusted verification parameters and forge the acceptance of invalid proofs",
            title: "Unprotected Verifying-Key Rotation",
            severity: FindingSeverity::Critical,
            remediation: "Authenticate a privileged admin with require_auth (or require_auth_for_args) before writing the verifying key to storage, mirroring the S010 upgrade-admin guard",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/Z010.md",
        },
        FindingCode {
            code: PQ_CLASSICAL_ONLY_AUTHORITY,
            category: "post_quantum",
            description: "An admin, upgrade, recovery or __check_auth path is authorised only by Ed25519/ECDSA signatures, which are not post-quantum secure",
            title: "Classical-Only Authority",
            severity: FindingSeverity::Info,
            remediation: "Add an ML-DSA key verified with env.crypto().ml_dsa_65_verify (Protocol 30), alongside the classical check or as the recovery authority",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/pq.md",
        },
        FindingCode {
            code: PQ_ML_DSA_REPLAY,
            category: "post_quantum",
            description: "ML-DSA verification uses an empty context over a message bound to no contract address, network id, nonce or expiry, so the signature replays across contracts, networks and time",
            title: "Replayable ML-DSA Signature",
            severity: FindingSeverity::High,
            remediation: "Pass a non-empty, contract-specific context and include env.current_contract_address(), the network id and a nonce or expiry in the signed message",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/pq.md",
        },
        FindingCode {
            code: PQ_KEY_ROTATION,
            category: "post_quantum",
            description: "An ML-DSA public key is written to storage without require_auth or a signature from the current key, or is rotated with immediate effect",
            title: "Unprotected or Immediate ML-DSA Key Rotation",
            severity: FindingSeverity::High,
            remediation: "Require admin authorisation or a signature by the current ML-DSA key, and stage new keys behind an activation delay",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/pq.md",
        },
        FindingCode {
            code: PQ_SIGNATURE_DOWNGRADE,
            category: "post_quantum",
            description: "One branch requires an ML-DSA signature while another branch accepts a classical signature for the same action",
            title: "Post-Quantum Signature Downgrade",
            severity: FindingSeverity::High,
            remediation: "Require the ML-DSA signature on every path (hybrid), or gate any classical-only path behind an expiring migration flag",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/pq.md",
        },
        FindingCode {
            code: PQ_BN254_ONLY_GUARD,
            category: "post_quantum",
            description: "A value transfer is authorised only by a BN254 pairing proof, whose soundness is not post-quantum secure",
            title: "Value Guarded Only by a BN254 Proof",
            severity: FindingSeverity::Info,
            remediation: "Document the assumption and add withdrawal limits, an ML-DSA-signed pause or recovery path, or a migration plan",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/pq.md",
        },
        FindingCode {
            code: PQ_ML_DSA_SIZE_MISMATCH,
            category: "post_quantum",
            description: "A key or signature length belongs to a different ML-DSA parameter set than the one the contract verifies, so those keys or signatures never verify",
            title: "ML-DSA Parameter-Set Size Mismatch",
            severity: FindingSeverity::Medium,
            remediation: "Use one parameter set throughout: verify call, stored key type and every length check or constant",
            doc_url: "https://github.com/HyperSafeD/Sanctifier/blob/main/docs/rules/pq.md",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn finding_codes_are_unique() {
        let codes = all_finding_codes();
        let unique: HashSet<&str> = codes.iter().map(|c| c.code).collect();
        assert_eq!(codes.len(), unique.len());
    }

    #[test]
    fn format_diagnostic_contains_code_title_and_remediation() {
        let code = lookup_finding_code(AUTH_GAP).expect("S001 must exist");
        let diag = code.format_diagnostic();
        assert!(diag.contains("S001"), "diagnostic must include the code");
        assert!(
            diag.contains("Missing Authorization Guard"),
            "diagnostic must include the title"
        );
        assert!(
            diag.contains("Remediation:"),
            "diagnostic must include the remediation label"
        );
        assert!(
            diag.contains("More info:"),
            "diagnostic must include the doc URL label"
        );
    }

    #[test]
    fn lookup_finding_code_returns_none_for_unknown_code() {
        assert!(lookup_finding_code("X999").is_none());
    }

    #[test]
    fn lookup_finding_code_returns_correct_entry() {
        let code = lookup_finding_code(REENTRANCY).expect("S013 must exist");
        assert_eq!(code.code, REENTRANCY);
        assert_eq!(code.category, "reentrancy");
    }

    #[test]
    fn includes_expected_codes() {
        let codes = all_finding_codes();
        assert!(codes.iter().any(|c| c.code == AUTH_GAP));
        assert!(codes.iter().any(|c| c.code == PANIC_USAGE));
        assert!(codes.iter().any(|c| c.code == ARITHMETIC_OVERFLOW));
        assert!(codes.iter().any(|c| c.code == LEDGER_SIZE_RISK));
        assert!(codes.iter().any(|c| c.code == STORAGE_COLLISION));
        assert!(codes.iter().any(|c| c.code == UNSAFE_PATTERN));
        assert!(codes.iter().any(|c| c.code == CUSTOM_RULE_MATCH));
        assert!(codes.iter().any(|c| c.code == EVENT_INCONSISTENCY));
        assert!(codes.iter().any(|c| c.code == SEP41_INTERFACE_DEVIATION));
        assert!(codes.iter().any(|c| c.code == HARDCODED_SECRET_KEY));
        assert!(codes.iter().any(|c| c.code == TRUNCATION_BOUNDS));
        assert!(codes.iter().any(|c| c.code == CONTRACTIMPORT_MISMATCH));
        assert!(codes.iter().any(|c| c.code == UNSAFE_PRNG));
        assert!(codes.iter().any(|c| c.code == UNCHECKED_EXTERNAL_CALL));
        assert!(codes.iter().any(|c| c.code == MISSING_STATE_EVENT));
        assert!(codes.iter().any(|c| c.code == INSTANCE_STORAGE_MISUSE));
        assert!(codes.iter().any(|c| c.code == RAW_INVOKE_CONTRACT));
        assert!(codes.iter().any(|c| c.code == SHALLOW_TEST));
        assert!(codes.iter().any(|c| c.code == TRANSFER_FROM_NO_ALLOWANCE));
        assert!(codes.iter().any(|c| c.code == MISSING_TTL_BUMP));
        assert!(codes.iter().any(|c| c.code == TAINT_PROPAGATION));
        assert!(codes.iter().any(|c| c.code == STATIC_REENTRANCY));
        assert!(codes.iter().any(|c| c.code == DEPRECATED_SDK_USAGE));
        assert!(codes.iter().any(|c| c.code == TIMESTAMP_RANDOMNESS));
        assert!(codes.iter().any(|c| c.code == REQUIRE_AUTH_FOR_ARGS));
        assert!(codes.iter().any(|c| c.code == GAS_EXHAUSTION_RISK));
    }

    #[test]
    fn includes_expected_zk_codes() {
        let codes = all_finding_codes();
        assert!(codes
            .iter()
            .any(|c| c.code == ZK_MISSING_PUBLIC_INPUT_BINDING));
        assert!(codes.iter().any(|c| c.code == ZK_HARDCODED_TRUSTED_SETUP));
        assert!(codes
            .iter()
            .any(|c| c.code == ZK_MISSING_VK_INTEGRITY_CHECK));
        assert!(codes.iter().any(|c| c.code == ZK_UNPROTECTED_VK_ROTATION));
    }

    #[test]
    fn zk_codes_match_the_canonical_catalogue() {
        // The Z-series numbering is defined by docs/rules/Z0NN.md and mirrored in
        // data/vulnerability-db.json. Guard against silent renumbering drift.
        assert_eq!(ZK_MISSING_NULLIFIER, "Z001");
        assert_eq!(ZK_INSECURE_RANDOMNESS, "Z002");
        assert_eq!(ZK_MISSING_PUBLIC_INPUT_BINDING, "Z003");
        assert_eq!(ZK_HARDCODED_TRUSTED_SETUP, "Z004");
        assert_eq!(ZK_MISSING_VK_INTEGRITY_CHECK, "Z005");
        assert_eq!(ZK_UNPROTECTED_VK_ROTATION, "Z010");
        assert_eq!(ZK_MISSING_MERKLE_INCLUSION, "Z014");
    }
}
