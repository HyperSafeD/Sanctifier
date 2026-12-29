# Frontend Offline and Dev Mode

This note documents how the dashboard behaves when backend analysis is unavailable and how contributors should develop safely in local/offline workflows.

## Scope and owner files

- In-browser engine: `frontend/app/lib/browser-analyzer.ts`, `frontend/public/wasm/`
- Optional analyze API route: `frontend/app/api/analyze/route.ts`
- Dashboard upload/parse flow: `frontend/app/dashboard/page.tsx`
- Upload controls: `frontend/app/components/DashboardHeader.tsx`
- Finding filter logic: `frontend/app/lib/finding-filters.ts`
- Upload validation: `frontend/app/lib/upload-validation.ts`

## Operational modes

### Local JSON-only mode (offline-safe)

- Users can still work fully from local JSON reports without calling backend analysis.
- Uploading or pasting JSON works without the `sanctifier` binary.
- This mode is ideal for UI iteration, triage review, and reproducible demos.

### Contract upload mode (offline-safe)

- Contracts are analyzed in the browser; nothing is uploaded and no `sanctifier` binary is needed.
- Files that are empty, over 250 KB, not a Soroban contract, or not valid Rust show an error, as does an analysis that takes longer than 30 seconds.
- The dashboard validates extension and size client-side before upload and surfaces errors immediately.

### Server-side API (optional)

- `/api/analyze` runs `sanctifier analyze --format json` only when `SANCTIFIER_BIN` is set, and returns `503` otherwise. No page depends on it.

### Finding-code filtering mode

- The findings panel supports exact finding-code search using canonical format `S###` (example: `S001`).
- Input is normalized to uppercase and validated before filtering.
- Legacy non-canonical codes are normalized to canonical `S` codes at transform time to keep filtering predictable.

## Dev guardrails

- Keep JSON parsing (`parseReport`) independent from runtime analysis so UI workflows remain available during backend outages.
- Preserve input limits and extension checks in the API route.
- Keep error strings user-readable because they are surfaced directly in the dashboard.
- If adding new dev flags or env vars, document defaults and fallback behavior in this file.
