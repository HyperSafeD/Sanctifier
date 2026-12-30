// Public usage numbers for /stats, read from the hosted Sanctifier API
// (services/api, `GET /v1/stats`). The page fetches on the server, so the
// browser never talks to the API and the site's CSP (connect-src 'self') is
// unchanged.

export const DEFAULT_STATS_URL = "https://api-production-ae375335.up.railway.app/v1/stats";

/** Clients the telemetry collector accepts (services/api/src/telemetry.rs). */
export const CLIENTS = ["cli", "action", "vscode", "web", "api"] as const;
export type Client = (typeof CLIENTS)[number];

export interface DailyRow {
  day: string;
  client: string;
  runs: number;
  distinct_callers: number;
}

export interface PublicStats {
  note: string;
  retention_days: number;
  daily: DailyRow[];
  top_rules_30d: { rule: string; runs: number }[];
  versions_30d: { version: string; runs: number }[];
  hosted_analyze_30d: { outcome: string; calls: number }[];
  generated_at: string;
}

export type StatsResult = { ok: true; stats: PublicStats } | { ok: false; error: string };

const num = (v: unknown) => (typeof v === "number" && Number.isFinite(v) && v >= 0 ? v : 0);
const str = (v: unknown) => (typeof v === "string" ? v : "");
const rows = (v: unknown): Record<string, unknown>[] =>
  Array.isArray(v) ? v.filter((r): r is Record<string, unknown> => !!r && typeof r === "object") : [];

/**
 * Builds of the tool marked as development (`0.0.0…`) or smoke tests are not
 * usage, so they never show on the public page.
 */
export function isDevVersion(version: string): boolean {
  return version === "" || version.startsWith("0.0.0") || /smoke|test|dev/i.test(version);
}

/** Validate the API payload; anything malformed becomes an empty field, never a crash. */
export function parseStats(raw: unknown): PublicStats {
  const o = raw && typeof raw === "object" ? (raw as Record<string, unknown>) : {};
  return {
    note: str(o.note) || "Opt-in telemetry only; real usage is higher.",
    retention_days: num(o.retention_days) || 90,
    daily: rows(o.daily)
      .map((r) => ({
        day: str(r.day),
        client: str(r.client),
        runs: num(r.runs),
        distinct_callers: num(r.distinct_callers),
      }))
      .filter((r) => /^\d{4}-\d{2}-\d{2}$/.test(r.day) && r.client !== ""),
    top_rules_30d: rows(o.top_rules_30d)
      .map((r) => ({ rule: str(r.rule), runs: num(r.runs) }))
      .filter((r) => r.rule !== "" && r.rule !== "smoke"),
    versions_30d: rows(o.versions_30d)
      .map((r) => ({ version: str(r.version), runs: num(r.runs) }))
      .filter((r) => !isDevVersion(r.version)),
    hosted_analyze_30d: rows(o.hosted_analyze_30d)
      .map((r) => ({ outcome: str(r.outcome), calls: num(r.calls) }))
      .filter((r) => r.outcome !== ""),
    generated_at: str(o.generated_at),
  };
}

export interface ClientTotals {
  client: string;
  runs: number;
}

/** Runs per client over the whole retention window, largest first. */
export function runsByClient(daily: DailyRow[]): ClientTotals[] {
  const totals = new Map<string, number>();
  for (const r of daily) totals.set(r.client, (totals.get(r.client) ?? 0) + r.runs);
  return [...totals.entries()]
    .map(([client, runs]) => ({ client, runs }))
    .sort((a, b) => b.runs - a.runs || a.client.localeCompare(b.client));
}

export interface DayTotal {
  day: string;
  runs: number;
  distinct_callers: number;
}

/**
 * One row per UTC day, summed across clients, oldest first. Distinct callers
 * are summed too, which can count one machine twice if it used two clients
 * that day; caller hashes rotate daily, so days cannot be combined into weeks.
 */
export function dailyTotals(daily: DailyRow[]): DayTotal[] {
  const byDay = new Map<string, DayTotal>();
  for (const r of daily) {
    const t = byDay.get(r.day) ?? { day: r.day, runs: 0, distinct_callers: 0 };
    t.runs += r.runs;
    t.distinct_callers += r.distinct_callers;
    byDay.set(r.day, t);
  }
  return [...byDay.values()].sort((a, b) => a.day.localeCompare(b.day));
}

/**
 * The last `n` UTC days ending at `end` (a `YYYY-MM-DD` day), with zero rows
 * for days that had no runs, so the chart keeps a fixed time scale.
 */
export function fillDays(totals: DayTotal[], end: string, n: number): DayTotal[] {
  const byDay = new Map(totals.map((t) => [t.day, t]));
  const last = new Date(`${end}T00:00:00Z`);
  if (Number.isNaN(last.getTime()) || n <= 0) return [];
  const out: DayTotal[] = [];
  for (let i = n - 1; i >= 0; i--) {
    const d = new Date(last.getTime() - i * 86_400_000).toISOString().slice(0, 10);
    out.push(byDay.get(d) ?? { day: d, runs: 0, distinct_callers: 0 });
  }
  return out;
}

export function totalRuns(daily: DailyRow[]): number {
  return daily.reduce((n, r) => n + r.runs, 0);
}

/** Server-side fetch with a short timeout; cached by Next for an hour. */
export async function fetchPublicStats(
  url: string = process.env.SANCTIFIER_STATS_URL || DEFAULT_STATS_URL,
  fetchImpl: typeof fetch = fetch,
): Promise<StatsResult> {
  try {
    const res = await fetchImpl(url, {
      headers: { accept: "application/json" },
      signal: AbortSignal.timeout(5000),
      next: { revalidate: 3600 },
    } as RequestInit);
    if (!res.ok) return { ok: false, error: `The stats service answered ${res.status}.` };
    return { ok: true, stats: parseStats(await res.json()) };
  } catch {
    return { ok: false, error: "The stats service could not be reached." };
  }
}
