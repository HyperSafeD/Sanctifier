# Sanctifier Telemetry

Telemetry is off by default. Sanctifier sends usage data only if you turn it on.

## What is sent

The CLI and the GitHub Action send one event per scan. The VS Code extension sends one event per session, when VS Code closes. An event has exactly these fields:

| Field | Example | Notes |
|---|---|---|
| `client` | `cli` | `cli`, `action` or `vscode` |
| `tool_version` | `0.1.0` | version of the CLI or extension, without pre-release or build suffixes for the CLI |
| `os` | `linux` | `linux`, `macos`, `windows` or `other` |
| `ci` | `true` | whether the `CI` environment variable is set; always `false` from VS Code |
| `duration_ms` | `412` | scan time; for VS Code, the total for the session |
| `rule_ids` | `["auth_gap"]` | built-in rules that matched, without counts; names of custom rules are left out |

Never sent: source code, file paths, contract, package or repository names, finding messages, keys or credentials.

## How to turn it on

**CLI**, for one run:

```bash
sanctifier --telemetry analyze ./contracts
```

For every scan of a project, run `sanctifier init --telemetry on`. This sets `telemetry = true` in `.sanctify.toml` and leaves the rest of an existing file alone. If you commit that file, the setting applies to everyone who scans the project, so agree on it with your team first.

**GitHub Action:**

```yaml
- uses: HyperSafeD/Sanctifier@main
  with:
    telemetry: "true"
```

The input decides for the Action, whatever `.sanctify.toml` says.

**VS Code:** turn on `sanctifier.telemetry.enabled` in your user settings. A workspace cannot turn it on for you, and nothing is sent unless VS Code's own `telemetry.telemetryLevel` is `all`.

## How to turn it off

- Set `SANCTIFIER_TELEMETRY=0`. This wins over every other setting, in all three clients.
- For a project, run `sanctifier init --telemetry off`.
- In VS Code, turn off `sanctifier.telemetry.enabled`.

The first time an event is delivered from your machine, the CLI prints one line saying what was sent and how to stop it. CI runners start clean, so there it appears on every run. VS Code shows a similar message once.

## Where it goes

Events go to the project's collector at `https://api-production-ae375335.up.railway.app/v1/telemetry`, hosted on Railway. To use your own collector instead:

```bash
export SANCTIFIER_TELEMETRY_URL="https://your-collector.example/ingest"
```

Sending waits at most two seconds. A failure is ignored and never changes the scan result or exit code.

## The hosted collector (`services/api`)

The project runs one collector at `POST /v1/telemetry` on the hosted API (source: [`services/api`](../../services/api)). It accepts only the fields in the table above and rejects any request that has others.

What the server stores with each event: the fields above, the date, and `sha256(sha256(secret_salt ‖ UTC date) ‖ client IP)`. That hash lets us count distinct callers per day. It changes every day, so a caller can't be followed across days, and the IP itself is never stored or logged.

The hosted analyze endpoint (`POST /v1/analyze`) never stores source code or findings. It records only: date, whether an API key was used, outcome, duration, number of findings, and the same daily hash.

Raw rows are deleted after **90 days**. Public aggregates are at `GET /v1/stats` and on the website's /stats page.
