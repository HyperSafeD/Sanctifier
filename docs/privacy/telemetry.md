# Sanctifier Telemetry

Sanctifier does not collect telemetry unless you explicitly enable it.

## What is sent

When telemetry is enabled, Sanctifier submits only:

- Rule IDs that matched during the scan
- Total analysis duration in milliseconds
- Sanitized tool version

It does not send:

- Source code
- File paths
- Contract names
- Repository URLs
- Secret keys or credentials

## How to enable

You can opt in with:

```bash
sanctifier init --telemetry on
```

or by setting the config file value:

```toml
telemetry = true
```

If you want to send telemetry to a private collector, set:

```bash
export SANCTIFIER_TELEMETRY_URL="https://your-collector.example/ingest"
```

## How to opt out

Telemetry is off by default. To disable it:

- Set `telemetry = false` in `.sanctify.toml`
- Or rerun `sanctifier init --telemetry off`
- Or unset `SANCTIFIER_TELEMETRY_URL`

## Privacy Notes

The telemetry payload is intentionally minimal so you can track feature usage without exposing analyzed code. If you do not set `SANCTIFIER_TELEMETRY_URL`, Sanctifier keeps the telemetry payload local and does not send it anywhere.

## The hosted collector (`services/api`)

The project runs one collector at `POST /v1/telemetry` on the hosted API (source: [`services/api`](../../services/api)). The CLI does not send to it unless you opt in.

It accepts exactly these fields and rejects any request with other fields:

| Field | Example | Notes |
|---|---|---|
| `tool_version` | `0.1.0` | short version string |
| `duration_ms` | `412` | capped at 24 h |
| `rule_ids` | `["S001","S010"]` | identifiers only, at most 200 |
| `client` | `cli` | one of `cli`, `action`, `vscode`, `web`, `api` (default `cli`) |
| `os` | `linux` | optional: `linux`, `macos`, `windows`, `other` |
| `ci` | `true` | optional: whether it ran in CI |

What the server stores with each event: the fields above, the date, and `sha256(sha256(secret_salt ‖ UTC date) ‖ client IP)`. That hash lets us count distinct callers per day. It changes every day, so a caller can't be followed across days, and the IP itself is never stored or logged.

The hosted analyze endpoint (`POST /v1/analyze`) never stores source code or findings. It records only: date, whether an API key was used, outcome, duration, number of findings, and the same daily hash.

Raw rows are deleted after **90 days**. Public aggregates are at `GET /v1/stats` and on the website's /stats page.
