# Sanctifier VS Code Extension — Privacy Policy

## Overview

The Sanctifier VS Code extension may collect anonymous usage telemetry to help us understand how developers use the extension and prioritize improvements.

**Telemetry is opt-in only** and is disabled by default. No data is sent unless you explicitly enable it.

## What we collect

When telemetry is enabled, the extension sends one event when VS Code closes, if it analyzed anything:

- `client`: always `vscode`
- `tool_version`: the version of the Sanctifier extension
- `os`: `linux`, `macos`, `windows` or `other`
- `ci`: always `false`
- `duration_ms`: total analysis time in the session
- `rule_ids`: the rule codes that matched (e.g. `S001`), without counts

## What we NEVER collect

We do not and will never collect:

- Source code or file contents
- File paths or workspace names
- Contract names or addresses
- Repository URLs
- Personal information (names, emails)
- Environment variables or secrets
- Any other identifiable information

## How we use the data

The collected data helps us:

- Understand which rules generate the most findings
- Prioritize bug fixes and feature development
- See which extension versions and operating systems are in use

## Data storage and transmission

- Data is sent via HTTPS to the project's own collector, hosted on Railway. No third-party analytics service is used.
- The collector does not store your IP address. It stores a salted hash of it that changes every day, to count distinct callers per day.
- Raw events are deleted after 90 days. Only totals are published.

Details: [Sanctifier telemetry](https://github.com/HyperSafeD/Sanctifier/blob/main/docs/privacy/telemetry.md).

## How to enable or disable telemetry

You can enable or disable telemetry at any time in VS Code settings:

1. Open Settings (`Cmd+,` or `Ctrl+,`)
2. Search for `sanctifier.telemetry.enabled`
3. Toggle the setting

Or in `settings.json`:

```json
{
  "sanctifier.telemetry.enabled": true
}
```

This is a user setting; a workspace cannot turn it on. Nothing is sent if VS Code's own `telemetry.telemetryLevel` is below `all`, or if the environment variable `SANCTIFIER_TELEMETRY` is `0`.

When you first install the extension, you will be prompted to opt in. If you decline, no telemetry data will be sent.

## Changes to this policy

We may update this privacy policy from time to time. Changes will be reflected in this file and noted in the extension's changelog.

## Contact

For questions about this privacy policy, please open an issue at:
https://github.com/HyperSafeD/Sanctifier/issues
