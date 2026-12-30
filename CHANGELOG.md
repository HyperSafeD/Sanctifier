# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
See [VERSIONING_POLICY.md](./VERSIONING_POLICY.md) for the detailed policy on what constitutes a breaking change for CLI flags, output schemas, and rule sets.

## Format Guidelines

- Each version section starts with `## [X.Y.Z] - YYYY-MM-DD`
- Sub-sections: `### Added`, `### Changed`, `### Deprecated`, `### Removed`, `### Fixed`, `### Security`
- Bullet points start with `-` and describe user-facing changes
- Reference issue/PR numbers where applicable

## [Unreleased]

### Added

- Opt-in telemetry works in the CLI, the GitHub Action (`telemetry` input) and the VS Code extension. It is off by
  default, and `SANCTIFIER_TELEMETRY=0` always turns it off. When it is on and `SANCTIFIER_TELEMETRY_URL` is unset, events
  now go to the project's collector. See [`docs/privacy/telemetry.md`](docs/privacy/telemetry.md) (#2252).
- `sanctifier init --telemetry on|off` updates an existing `.sanctify.toml` instead of refusing to run.

- Vulnerability database schema (`schemas/vulnerability-db.json`) accepts an optional `rule`
  field (finding code such as `Z001`) on entries; the bundled database already used it on its
  ZK entries, which previously failed `npm run lint:db`.

- Frontend: breadcrumb navigation, a `/contracts` explorer (search, risk filter, sort, risk badges), a `/audit`
  report page with PDF and SARIF export, and a global ⌘K / Ctrl+K command palette (#1672, #1674, #1675, #1677).

- `AuthGapRule::check_many` / `AuthGapRule::fix_many` — rayon-backed batch APIs that analyse many
  sources concurrently, one task per source, with index-aligned results. Documented in
  [`docs/rules/s001-auth-gap.md`](docs/rules/s001-auth-gap.md).
- New `parallel` feature on `sanctifier-core` (default on, enabled by `sanctifier-cli`, off for
  wasm32) gating the rayon dependency. The batch APIs remain available without it and run serially.
- `DashboardProvider` — a `useReducer` + Context store for dashboard view state, replacing fourteen
  page-level `useState` hooks in `frontend/app/dashboard/page.tsx`. State and actions are exposed
  through separate contexts so dispatch-only consumers do not re-render on unrelated state changes.
- Unit tests for `CallGraph` (23 cases covering empty/undefined input, the large-graph guard,
  layout, label truncation, edge routing, and accessibility) and for `DashboardProvider` (20 cases).

### Changed

- Frontend theme state now uses the ThemeProvider-managed `data-theme` attribute as the CSS
  source of truth, with the pre-hydration bootstrap honoring light, dark, system, and
  high-contrast preferences (#1349).
- The reentrancy-guard reference now documents and regression-tests its typed
  `StorageKey::Guard` key against legacy string-key collisions (#1340).
- Improved grammar and terminology throughout the getting-started guide (#1341).
- Added configuration-driven CLI integration coverage for JSON and SARIF output (#1348).
- README, `frontend/README.md` and `docs/PACKAGING_AND_INSTALL.md` installation guides corrected:
  `sanctifier-cli` builds `sanctifier-core` with default features off, so installing it never
  compiles Z3 and `--no-default-features` was a no-op on the CLI. libz3 is required only for
  workspace-from-source builds. Added the npm/npx, Homebrew, Scoop and winget channels, the
  Node.js 20+ / npm 10+ dashboard requirement, and a `sanctifier-core` feature-flag table.

## [v1.0.0-mainnet] - 2026-07-27

### Added

- Read-only contract-interaction fork-test suite (`tests/mainnet-fork/`) executing `sanctifier-core` static analysis against real mainnet Soroban contracts.
- Scheduled CI workflow (`.github/workflows/mainnet-fork-ci.yml`) to run mainnet fork tests periodically and surface findings/crashes.
- Dedicated GitHub issue template `.github/ISSUE_TEMPLATE/mainnet_signoff.md` enforcing 2 reviewer sign-offs before mainnet release cutover.
- Docker image published to ghcr.io/hypersafed/sanctifier on each release
- npm wrapper @hypersafed/sanctifier-cli for npx usage without Rust toolchain
- Homebrew formula for macOS and Linux (brew install HyperSafeD/sanctifier/sanctifier)
- `scripts/release.sh` to automate version bumps across all manifests
- `action.yml` now supports `use-docker` input for containerized analysis


- **S012 (SEP-41) Hardening**: Comprehensive improvements to SEP-41 token interface checks
  - Enhanced module-level documentation in `tooling/sanctifier-core/src/sep41.rs` with usage examples, safety considerations, and contribution guidelines
  - Added 19 integration tests in `tooling/sanctifier-core/tests/sep41_tests.rs` covering all issue types (MissingFunction, SignatureMismatch, AuthorizationMismatch), edge cases, and robustness scenarios
  - Created detailed rule documentation at `docs/rules/s012-sep41-interface.md` with examples, remediation guidance, and limitations
  - Added fully-compliant reference implementation in `examples/sep41-compliant-token.rs` demonstrating production-ready SEP-41 token
  - Enhanced test fixture at `contracts/fixtures/finding-codes/s012_token_interface.rs` to demonstrate all three issue types
  - Updated `DOCUMENTATION_INDEX.md` to reference S012 documentation
  - Improved inline comments explaining candidate detection heuristic, graceful error handling, and deterministic output ordering
- CHANGELOG.md to track project changes
- Conventional Commits specification for commit messages
- `data/release-manifest.json` — single source of truth for release artifacts
  (data/ + schemas/) consumed by the provenance pipeline.
- `scripts/validate_release_artifacts.js` and the `npm run lint:release-artifacts`
  target — verifies schema `$schema` declarations, version stability of
  `analysis-output.json` `schema_version`, and CHECKSUMS coverage.
- `docs/release-artifacts-threat-model.md` — threat model and operational
  guarantees for release artifacts.

### Changed

- `scripts/verify-artifacts.sh` and `scripts/generate-provenance.sh` are now
  manifest-driven (read file list from `data/release-manifest.json`) and use
  `set -euo pipefail`, atomic temp-file writes, and a portable
  `sha256sum` / `shasum -a 256` fallback.
- `CHECKSUMS.txt` now covers every release artifact declared in the manifest
  (12 files, up from 3).  The line format is unchanged; existing
  `grep -v '^#' CHECKSUMS.txt | sha256sum -c` workflows keep working.
- `.github/workflows/provenance.yml` attests every manifest artifact plus
  `CHECKSUMS.txt` (subject list is computed from the manifest, not hardcoded).

### Deprecated

### Removed

### Fixed

### Security

- Closes the coverage gap where 3 of 6 schemas and 5 of 6 data files shipped
  unattested.  Tampering with a previously-uncovered file is now detectable
  via `gh attestation verify` or `sha256sum -c CHECKSUMS.txt`.
