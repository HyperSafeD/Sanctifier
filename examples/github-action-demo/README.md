# Sanctifier GitHub Action demo

A minimal, deliberately vulnerable Soroban contract plus the workflow that
scans it. Copy the workflow into any repository and Sanctifier will report
findings inline on pull requests.

## Files

- `src/lib.rs` — a small contract with two planted bugs: a missing
  `require_auth` (`set_admin`) and unchecked arithmetic (`deposit`).
- `.github/workflows/sanctifier.yml` — the complete workflow.

## Try it

1. Copy `.github/workflows/sanctifier.yml` into `.github/workflows/` of a
   repository that contains Soroban contracts (or this whole folder as the
   root of a new repo).
2. Push a branch and open a pull request.
3. The **Sanctifier** workflow runs:
   - it builds `sanctifier-cli` from the action checkout,
   - scans the repository,
   - uploads `sanctifier-results.sarif` (SARIF 2.1.0 with rule metadata) to
     GitHub code scanning,
   - the job fails because findings were detected (`--exit-code`).
4. Open **Security → Code scanning alerts** to see the findings with file,
   line, rule description and remediation link.

## Notes

- The job is expected to fail while the planted bugs are present. Fix them
  (add `admin.require_auth()` and use `checked_add`) and the workflow turns
  green.
- SARIF upload needs `security-events: write` permission, which the snippet
  already sets. Uploads are skipped for pull requests from forks, where the
  token is read-only.
- Pin the action to a tag (e.g. `HyperSafeD/Sanctifier@v0.1.0`) once releases
  exist, instead of `@main`.
