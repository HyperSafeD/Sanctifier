# sanctifier-api

The hosted Sanctifier service ([#2251](https://github.com/HyperSafeD/Sanctifier/issues/2251)). It runs on Railway with a Postgres database.

| Route | What it does |
|---|---|
| `GET /health` | `{status, version, commit, database, stuck_scans}`; 503 when degraded |
| `POST /v1/analyze` | Body `{"source": "<Rust source>"}`. Returns the same `ScanReport` as the in-browser scanner (`sanctifier_wasm::scan_native`, the full rule registry) |
| `POST /v1/telemetry` | Opt-in anonymous usage event; fields in [docs/privacy/telemetry.md](../../docs/privacy/telemetry.md) |
| `GET /v1/stats` | Public aggregates of opt-in telemetry and hosted-analyze usage (cached 5 min) |

## Analyze limits
- Source up to 250 KB, the same cap the website uses.
- **Nesting depth up to 256** brackets (`()[]{}`, outside strings and line comments). Deeper input returns `422 NESTING_TOO_DEEP` before parsing, because a stack overflow in the parser would kill the whole service and can't be caught. This is the one place the API can differ from the browser, which may still try such a file in its worker.
- Invalid Rust returns `422` with `parse_error` set. It is never reported as a clean file.
- 10 s timeout (`504`), at most `MAX_CONCURRENT_SCANS` scans at once (`503 BUSY`).
- Rate limits per client IP: `ANON_ANALYZE_PER_MIN` (default 10) without a key, and `KEY_ANALYZE_PER_MIN` (default 120) with `Authorization: Bearer <key>` from `API_KEYS`. A wrong key returns 401.
- Source and findings are never stored. See the privacy doc for what is recorded.

## Configuration

| Variable | Required | Default | |
|---|---|---|---|
| `DATABASE_URL` | for telemetry/stats | none | Postgres; migrations run at startup |
| `TELEMETRY_SALT` | with `DATABASE_URL` | none | ≥32 random characters; secret |
| `API_KEYS` | no | none | comma-separated, each ≥24 characters |
| `CLIENT_IP_HEADER` | no | `x-real-ip` | header the proxy sets with the client IP |
| `CORS_ORIGINS` | no | none | browser origins allowed to call the API |
| `MAX_CONCURRENT_SCANS` | no | 4 | |
| `PORT` | set by Railway | 8080 | |

## Develop

```bash
cargo test -p sanctifier-api
cargo run -p sanctifier-api          # no DATABASE_URL: analyze works, telemetry/stats return 503
cargo build --profile api -p sanctifier-api   # production profile (panic = "unwind")
```

## Deploy
Railway builds `services/api/Dockerfile` from the repository root (`RAILWAY_DOCKERFILE_PATH=services/api/Dockerfile`), with the healthcheck at `/health`.
