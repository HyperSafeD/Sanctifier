# Contracts

This directory contains the Soroban contracts used by Sanctifier for analysis, fixture generation, and security regression testing.

## Contract catalog

- `allowance-race`: Demonstrates the classic ERC-20 `approve → transferFrom` race
  condition with safe `increase_allowance` / `decrease_allowance` helpers.
- `amm-pool`: Automated market-maker fixture for slippage and reserve-invariant checks.
- `benchmark`: Performance benchmark harness with compile-time WASM-size and
  CPU-instruction ceilings for token and vesting contracts.
- `bridge`: Cross-chain lock/unlock bridge fixture where `pause` and `unpause` are
  gated by a **single admin** key rather than a threshold of signers. It is the primary
  fixture for exercising the `single_admin_attestation` Sanctifier rule (centralization
  risk: one key can halt all cross-chain transfers) and the `unchecked_replay` rule
  (transfer hashes are recorded but the replay-prevention path is verified by analysis).
  See [`contracts/bridge/src/lib.rs`](bridge/src/lib.rs) for the full lock/unlock lifecycle.
- `deposit-withdraw`: Demonstrates the auth-gap vulnerability (S001) — a `withdraw`
  function without `require_auth` that can be drained by any caller.
- `flashloan-token`: Flash-loan execution fixture for temporary-balance safety checks.
- `governance`: Token-weighted on-chain governor that lets any address with sufficient token balance submit proposals, collect for/against/abstain votes during a configurable voting window, and queue succeeded proposals through a `timelock` before execution. It is the primary fixture for exercising the `unchecked_external_call` rule (the timelock `schedule` and `execute` cross-contract calls use `invoke_contract`) and verifies that the S001 auth-gap rule correctly recognises `require_auth_for_args` guards on `queue`, `execute`, and `cancel`. See [`contracts/governance/src/lib.rs`](governance/src/lib.rs) for the full proposal lifecycle.
- `kani-poc`: Model-checking fixture used by formal verification workflows.
- `multisig`: N-of-M multisignature wallet where a configurable threshold of `N` out of
  `M` registered signers must approve a transaction before it executes. It exercises
  the `sanctifier-core` rules for threshold enforcement, signer-set integrity, and
  replay-protection, making it the reference crate for multi-party authorization analysis.
- `multisig-no-recovery`: Demonstrates the stuck-state vulnerability — an N-of-M multisig
  with no signer rotation, guardian, or recovery path.
- `my-contract`: Baseline token-like contract used for deterministic testing/fuzzing examples.
- `oracle`: Price-feed fixture for stale-data and trust-boundary validation.
- `private-transfer`: Zcash-style shielded-balance private transfer demo using Groth16
  ZK proofs with hidden amounts and identities.
- `proxy`: Upgradeability fixture that emits governance-relevant upgrade/admin events.
- `reentrancy-guard`: Reentrancy defense fixture contract.
- `runtime-guard-wrapper`: Runtime guard and monitoring wrapper fixture.
- `security-disclaimers`: Standardized security disclaimers and safe usage guidelines
  module with runtime safety checks and security levels (CRITICAL/HIGH/MEDIUM/LOW).
- `sep41-compliance`: Standardized SEP-41 token-interface compliance suite that
  verifies all ten SEP-41 functions across contracts.
- `shadowing-example`: Demonstrates variable-shadowing patterns and safer alternatives.
- `test-support`: Shared test helpers (Env, token, asserts, SEP-41 compliance harness)
  to reduce CI compile times across contracts.
- `allowance-race`: ERC-20 style `approve` → `transfer_from` race fixture, with safe `increase_allowance`/`decrease_allowance` helpers.
- `amm-pool`: Automated market-maker fixture for slippage and reserve-invariant checks.
- `benchmark`: Benchmarking fixture contract used directly by `sanctifier-core/benches`. It
  models the SEP-41 token and vesting contracts under compile-time WASM-size and
  CPU-instruction ceilings (defined in `src/budgets.rs`), exercising the resource-budget
  rules that Sanctifier enforces. Each benchmark test passes only if the measured operation
  completes within the Soroban host's default resource budget; failures indicate a contract
  has grown past its agreed limits and must be optimised before merge.
- `bridge`: Cross-chain lock/unlock bridge where `pause`/`unpause` are controlled by a
  single admin key, making it the primary fixture for the `single_admin_attestation`
  (centralization risk) and `unchecked_replay` Sanctifier rules.
- `deposit-withdraw`: Auth-gap fixture (S001) with an unauthenticated `withdraw_unsafe` and the one-line fix.
- `flashloan-token`: Flash-loan execution fixture for temporary-balance safety checks.
- `governance`: Token-weighted on-chain governor that lets any address with sufficient token balance submit proposals, collect for/against/abstain votes during a configurable voting window, and queue succeeded proposals through a `timelock` before execution. It is the primary fixture for exercising the `unchecked_external_call` rule (the timelock `schedule` and `execute` cross-contract calls use `invoke_contract`) and verifies that the S001 auth-gap rule correctly recognises `require_auth_for_args` guards on `queue`, `execute`, and `cancel`. See [`contracts/governance/src/lib.rs`](governance/src/lib.rs) for the full proposal lifecycle.
- `kani-poc`: Model-checking fixture used by formal verification workflows.
- `multisig`: N-of-M multisignature wallet where a configurable threshold of `N` out of
  `M` registered signers must approve a transaction before it executes. It exercises
  the `sanctifier-core` rules for threshold enforcement, signer-set integrity, and
  replay-protection, making it the reference crate for multi-party authorization analysis.
  See [`docs/multisig.md`](../docs/multisig.md) for the proposal flow, recovery path and
  what to look for in a Sanctifier report.
- `multisig-no-recovery`: Intentionally vulnerable multisig with no signer-recovery path, to contrast with `multisig`.
- `my-contract`: Baseline token-like contract used for deterministic testing/fuzzing examples.
- `oracle`: Price-feed fixture for stale-data and trust-boundary validation.
- `private-transfer`: Shielded-balance private transfer example (shield, transfer, unshield) that calls a Groth16 verifier.
- `proxy`: Upgradeability fixture that emits governance-relevant upgrade/admin events. See [`docs/proxy.md`](../docs/proxy.md) for the pattern, what Sanctifier reports on it, and how to reproduce.
- `reentrancy-guard`: Reentrancy defense fixture contract.
- `runtime-guard-wrapper`: Runtime guard and monitoring wrapper fixture.
- `security-disclaimers`: Shared security-disclaimer and safe-usage module used by the other contracts, with runtime configuration checks.
- `sep41-compliance`: Standard SEP-41 token-interface conformance suite run against every token contract.
- `shadowing-example`: Demonstrates variable-shadowing patterns and safer alternatives.
- `test-support` (package `sanctifier-test-support`): Shared Soroban test helpers (environment setup, mocked auth, token clients, SEP-41 harness) compiled once for all contract tests.
- `timelock`: Delayed execution fixture for governance sequencing.
- `token-with-bugs`: Intentionally vulnerable token fixture for negative-path validation.
- `unsafe-prng-example`: Fixture exposing predictable randomness usage.
- `vesting`: Vesting flow fixture for time-gated token release logic.
- `vulnerable-contract`: Intentionally unsafe contract used to verify detector coverage.
- `zk-verifier`: Reference Groth16 proof-verifier contract with nullifier-set storage,
  public-input binding, access-controlled VK rotation (multisig+timelock), and Kani
  proof harnesses (Z001, Z003, Z005, Z010).

## Fixture notes

- Event-emission fixture notes live in `runtime-guard-wrapper` and `proxy`. Upgrade-pattern notes for `proxy` are in [`docs/proxy.md`](../docs/proxy.md).
- Storage-collision fixture notes live in `runtime-guard-wrapper` and `shadowing-example`.
- Unhandled-`Result` fixture notes live in `runtime-guard-wrapper` and `token-with-bugs`.
- SEP-41 conformance fixtures live in `my-contract` and `fixtures/finding-codes/s012_token_interface.rs`.
## Structure
- `vulnerable-contract/`: A reference implementation demonstrating common security pitfalls Sanctifier can detect.
- `fixtures/finding-codes/`: Scan fixtures mapped to `S001` through `S012`.
- `scripts/`: Testnet deployment script (`testnet-deploy.sh`) for deploying contracts to testnet.
- `fixtures/`: Additional fixture contracts and XDR construction examples (`auth_gap_contract.rs`, `xdr_raw_construction.rs`, `versioning/`).
- `MIGRATION_NOTES.md`: Migration notes for security disclaimer updates across contracts.

## Other directories and files

These are not contract crates:

- `fixtures/`: Source-only scan fixtures. `fixtures/finding-codes/` maps to `S001` through `S012`; `fixtures/versioning/` documents the versioning conventions and named fixtures.
- `scripts/`: Helper scripts (`testnet-deploy.sh`).
- `MIGRATION_NOTES.md`: Notes on the security-disclaimers migration.

## Keeping this list current

Every directory under `contracts/` that has a `Cargo.toml` should appear in the catalog above. To check:

```bash
for d in contracts/*/; do [ -f "$d/Cargo.toml" ] && basename "$d"; done
```

## 🔐 Security Disclaimers

All contracts in this directory include standardized security disclaimers and safe usage guidelines:

- **Security Levels:** Critical, High, Medium, Low based on risk exposure
- **Disclaimer Categories:** Audit, Usage, Upgrade, Emergency
- **Runtime Validation:** Security configuration checks in sensitive operations
- **Documentation:** Comprehensive security considerations in each contract

For detailed implementation guidance, see [Contract Security Disclaimers Guide](../docs/contract-security-disclaimers.md).

## Development

Run tests for one contract:

```bash
cargo test -p runtime-guard-wrapper
```

Run analysis for the full contracts tree:

```bash
sanctifier analyze contracts
```

For finding-code focused fixture scans:
```bash
sanctifier analyze contracts/fixtures/finding-codes --format json
```

Run security disclaimer tests:

```bash
cargo test -p security-disclaimers
```

## Real-mainnet Fork Corpus

The contracts above are **synthetic fixtures** — hand-written or generated
specifically to exercise individual detectors.  Real mainnet contracts often
contain patterns (complex generics, large codebases, macro-heavy code,
multi-hop call chains) that synthetic fixtures don't exercise.

A complementary **read-only mainnet fork corpus** lives in
[`tests/mainnet-fork/`](../tests/mainnet-fork/README.md).  It curates real,
publicly-deployed Soroban contracts and runs the full analysis engine against
them periodically in CI — without submitting any transaction to mainnet.

See [`tests/mainnet-fork/corpus.json`](../tests/mainnet-fork/corpus.json) for
the list of contracts and
[`.github/workflows/mainnet-fork-ci.yml`](../.github/workflows/mainnet-fork-ci.yml)
for the scheduled CI job.
