import type { Metadata } from "next";
import users from "@/data/users.json";
import {
  dailyTotals,
  fetchPublicStats,
  fillDays,
  runsByClient,
  totalRuns,
  type PublicStats,
} from "@/app/lib/public-stats";

export const metadata: Metadata = {
  title: "Usage | Sanctifier",
  description: "Public, opt-in usage numbers for Sanctifier",
};

// Rebuilt at most once an hour; the API is never called from the browser.
export const revalidate = 3600;

interface Listed {
  name: string;
  repo: string;
  uses?: string[];
  since?: string;
}

const EMPTY: PublicStats = {
  note: "Opt-in telemetry only; real usage is higher.",
  retention_days: 90,
  daily: [],
  top_rules_30d: [],
  versions_30d: [],
  hosted_analyze_30d: [],
  generated_at: "",
};

const card =
  "rounded-xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 p-5 theme-high-contrast:bg-black theme-high-contrast:border-white";

function Empty({ children }: { children: React.ReactNode }) {
  return <p className="text-sm text-zinc-500 dark:text-zinc-400">{children}</p>;
}

function Bars({ items }: { items: { label: string; value: number }[] }) {
  const max = Math.max(1, ...items.map((i) => i.value));
  return (
    <ul className="space-y-2">
      {items.map((i) => (
        <li key={i.label} className="text-sm">
          <div className="flex justify-between gap-4">
            <span className="font-mono truncate">{i.label}</span>
            <span className="tabular-nums text-zinc-600 dark:text-zinc-300">{i.value.toLocaleString("en-US")}</span>
          </div>
          <div className="mt-1 h-2 rounded bg-zinc-100 dark:bg-zinc-800">
            <div className="h-2 rounded bg-indigo-500" style={{ width: `${(i.value / max) * 100}%` }} />
          </div>
        </li>
      ))}
    </ul>
  );
}

export default async function StatsPage() {
  const result = await fetchPublicStats();
  const stats = result.ok ? result.stats : EMPTY;
  const days = dailyTotals(stats.daily);
  const today = (stats.generated_at || new Date().toISOString()).slice(0, 10);
  const span = fillDays(days, today, stats.retention_days);
  const clients = runsByClient(stats.daily);
  const runs = totalRuns(stats.daily);
  const hosted = stats.hosted_analyze_30d.reduce((n, r) => n + r.calls, 0);
  const listed = (users as Listed[]).filter((u) => u && u.name && u.repo);
  const peak = Math.max(1, ...span.map((d) => d.runs));

  return (
    <div className="min-h-screen bg-zinc-50 dark:bg-zinc-950 text-zinc-900 dark:text-zinc-100">
      <div className="max-w-5xl mx-auto px-4 sm:px-6 py-12 space-y-8">
        <header className="space-y-3">
          <h1 className="text-3xl font-bold">Usage</h1>
          <p className="text-zinc-600 dark:text-zinc-300">
            These numbers come only from people who turned telemetry on, so real usage is higher. Development and
            test builds are left out. Telemetry sends no source code, file paths or IP addresses. See the{" "}
            <a
              className="underline"
              href="https://github.com/HyperSafeD/Sanctifier/blob/main/docs/privacy/telemetry.md"
            >
              telemetry policy
            </a>
            .
          </p>
          {!result.ok && (
            <p role="status" className="rounded-lg border border-amber-300 bg-amber-50 px-4 py-2 text-sm text-amber-900 dark:border-amber-700 dark:bg-amber-950 dark:text-amber-200">
              {result.error} Showing empty numbers until it is back.
            </p>
          )}
        </header>

        <section className="grid gap-4 sm:grid-cols-3" aria-label="Totals">
          <div className={card}>
            <p className="text-sm text-zinc-500 dark:text-zinc-400">Opt-in runs, last {stats.retention_days} days</p>
            <p className="mt-1 text-3xl font-semibold tabular-nums">{runs.toLocaleString("en-US")}</p>
          </div>
          <div className={card}>
            <p className="text-sm text-zinc-500 dark:text-zinc-400">Days with at least one run</p>
            <p className="mt-1 text-3xl font-semibold tabular-nums">{days.length}</p>
          </div>
          <div className={card}>
            <p className="text-sm text-zinc-500 dark:text-zinc-400">Hosted API scans, last 30 days</p>
            <p className="mt-1 text-3xl font-semibold tabular-nums">{hosted.toLocaleString("en-US")}</p>
          </div>
        </section>

        <section className={card} aria-labelledby="per-day">
          <h2 id="per-day" className="text-lg font-semibold mb-4">Runs per day</h2>
          {days.length === 0 ? (
            <Empty>No opt-in runs recorded yet.</Empty>
          ) : (
            <>
              <div
                className="flex h-32 items-end gap-px border-b border-zinc-200 dark:border-zinc-800"
                role="img"
                aria-label={`Runs per day for the last ${span.length} days; busiest day had ${peak} ${peak === 1 ? "run" : "runs"}`}
              >
                {span.map((d) => (
                  <div
                    key={d.day}
                    title={`${d.day}: ${d.runs} runs, ${d.distinct_callers} distinct callers`}
                    className={`flex-1 rounded-t ${d.runs > 0 ? "bg-indigo-500" : "bg-transparent"}`}
                    style={{ height: d.runs > 0 ? `${Math.max(4, (d.runs / peak) * 100)}%` : "0" }}
                  />
                ))}
              </div>
              <p className="mt-2 text-xs text-zinc-500 dark:text-zinc-400">
                Last {span.length} days to {today} (UTC), busiest day {peak} {peak === 1 ? "run" : "runs"}. Distinct callers are counted per day, because the
                anonymous caller hashes change every day, so the days can&apos;t be added up into weekly or monthly users.
              </p>
            </>
          )}
        </section>

        <div className="grid gap-4 md:grid-cols-3">
          <section className={card} aria-labelledby="by-client">
            <h2 id="by-client" className="text-lg font-semibold mb-4">By client</h2>
            {clients.length === 0 ? (
              <Empty>No data yet.</Empty>
            ) : (
              <Bars items={clients.map((c) => ({ label: c.client, value: c.runs }))} />
            )}
          </section>
          <section className={card} aria-labelledby="top-rules">
            <h2 id="top-rules" className="text-lg font-semibold mb-4">Top rules, last 30 days</h2>
            {stats.top_rules_30d.length === 0 ? (
              <Empty>No findings reported yet.</Empty>
            ) : (
              <Bars items={stats.top_rules_30d.slice(0, 10).map((r) => ({ label: r.rule, value: r.runs }))} />
            )}
          </section>
          <section className={card} aria-labelledby="versions">
            <h2 id="versions" className="text-lg font-semibold mb-4">Versions, last 30 days</h2>
            {stats.versions_30d.length === 0 ? (
              <Empty>No released versions reported yet.</Empty>
            ) : (
              <Bars items={stats.versions_30d.map((v) => ({ label: v.version, value: v.runs }))} />
            )}
          </section>
        </div>

        <section className={card} aria-labelledby="projects">
          <h2 id="projects" className="text-lg font-semibold mb-2">Projects using Sanctifier</h2>
          <p className="text-sm text-zinc-600 dark:text-zinc-300 mb-4">
            Projects list themselves by opening a pull request against{" "}
            <a className="underline" href="https://github.com/HyperSafeD/Sanctifier/blob/main/frontend/data/README.md">
              frontend/data/users.json
            </a>
            .
          </p>
          {listed.length === 0 ? (
            <Empty>No projects listed yet.</Empty>
          ) : (
            <ul className="divide-y divide-zinc-200 dark:divide-zinc-800">
              {listed.map((u) => (
                <li key={u.repo} className="py-2 flex flex-wrap justify-between gap-2 text-sm">
                  <a className="font-medium underline" href={`https://github.com/${u.repo}`}>
                    {u.name}
                  </a>
                  <span className="text-zinc-500 dark:text-zinc-400">
                    {(u.uses ?? []).join(", ")}
                    {u.since ? ` · since ${u.since}` : ""}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>

        {stats.generated_at && (
          <p className="text-xs text-zinc-500 dark:text-zinc-400">Data generated {stats.generated_at.slice(0, 16).replace("T", " ")} UTC, refreshed hourly.</p>
        )}
      </div>
    </div>
  );
}
