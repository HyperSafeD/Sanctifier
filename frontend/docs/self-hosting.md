# Self-hosting Sanctifier Frontend

This guide describes the safe defaults and module boundaries to keep when running the frontend in your own infrastructure.

## Runtime boundaries

- `app/lib/browser-analyzer.ts` runs the analysis engine in the visitor's browser. `/scan`, `/playground`, `/dashboard` and `/terminal` all use it; contracts are not uploaded.
- `public/wasm/` holds the engine build it loads. After changing the engine, rebuild it with `scripts/build-browser-wasm.sh`.
- `app/api/analyze/route.ts` is an optional server-side API: upload validation, rate limiting, and process execution.
- `lib/csp.ts` and `proxy.ts` own the Content-Security-Policy. Each page response carries a fresh nonce, so pages are rendered per request.
- `app/lib/report-ingestion.ts` owns JSON parsing and workspace normalization for dashboard rendering.
- `app/lib/scan-progress.ts` owns deterministic scan progress phases for the scanner UI.
- `app/lib/transform.ts` owns schema normalization and finding transformation.

Keeping these boundaries avoids UI regressions when API payloads evolve.

## Environment variables

The site works with none of these set. Server routes stay closed until they are configured.

- `SANCTIFIER_BIN`: path or command name for the Sanctifier CLI binary. Setting it turns on `/api/analyze` and `/api/v1/analyze`; when unset they return `503`.
  - Example: `SANCTIFIER_BIN=/usr/local/bin/sanctifier`
  - `/api/analyze` needs no key, so anyone who can reach the server can start analyses, subject to the rate limit.
- `API_KEYS`: comma-separated keys accepted in the `x-api-key` header by `/api/v1/analyze` and `/api/recent-findings`. When unset, nobody can use them.
- `TRUSTED_IP_HEADER`: the header in which your own proxy puts the client address, for example `x-real-ip`. Used to rate limit `/api/analyze` per client. Only name a header that your proxy overwrites, because callers can forge any other. When unset, all callers share one limit. Not needed on Vercel.
- `METRICS_TOKEN`: bearer token for `/metrics`. When unset, the endpoint is closed in production.

## Deployment defaults

- Keep upload validation enabled (`.rs` only, UTF-8, size limits).
- Keep rate limiting enabled for `/api/analyze`. Counts are kept in memory, so each server instance has its own limit and a restart resets it.
- Keep `runtime = "nodejs"` for the analyze route.
- Keep deterministic progress phases in `scan-progress.ts` for predictable user output and easier debugging.

## Quick verification

From `frontend/`:

```bash
npm ci
npm run build
npm run test:e2e:production
npm run test:e2e:schema
```

The first suite scans contracts in a real browser against the production build. The second verifies schema-driven dashboard rendering paths used by uploaded/parsed reports.
