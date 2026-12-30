import { describe, expect, it, vi } from "vitest";
import {
  dailyTotals,
  fetchPublicStats,
  fillDays,
  isDevVersion,
  parseStats,
  runsByClient,
  totalRuns,
} from "./public-stats";

const sample = {
  note: "Opt-in telemetry only; real usage is higher.",
  retention_days: 90,
  daily: [
    { day: "2026-12-29", client: "cli", runs: 5, distinct_callers: 2 },
    { day: "2026-12-29", client: "action", runs: 3, distinct_callers: 1 },
    { day: "2026-12-28", client: "cli", runs: 1, distinct_callers: 1 },
    { day: "not-a-day", client: "cli", runs: 99, distinct_callers: 9 },
  ],
  top_rules_30d: [
    { rule: "auth_gap", runs: 4 },
    { rule: "smoke", runs: 1 },
  ],
  versions_30d: [
    { version: "0.2.0", runs: 7 },
    { version: "0.0.0-smoketest", runs: 1 },
  ],
  hosted_analyze_30d: [{ outcome: "ok", calls: 12 }],
  generated_at: "2026-12-30T11:40:11Z",
};

describe("parseStats", () => {
  it("keeps valid rows and drops dev builds, smoke rows and bad days", () => {
    const s = parseStats(sample);
    expect(s.daily).toHaveLength(3);
    expect(s.top_rules_30d).toEqual([{ rule: "auth_gap", runs: 4 }]);
    expect(s.versions_30d).toEqual([{ version: "0.2.0", runs: 7 }]);
    expect(s.hosted_analyze_30d).toEqual([{ outcome: "ok", calls: 12 }]);
  });

  it("turns an empty or malformed payload into zero states", () => {
    for (const raw of [null, {}, "x", { daily: "nope", top_rules_30d: [null, 3] }]) {
      const s = parseStats(raw);
      expect(s.daily).toEqual([]);
      expect(s.top_rules_30d).toEqual([]);
      expect(s.versions_30d).toEqual([]);
      expect(s.retention_days).toBe(90);
      expect(s.note).toMatch(/real usage is higher/);
    }
  });

  it("clamps negative and non-numeric counts to zero", () => {
    const s = parseStats({ daily: [{ day: "2026-12-29", client: "cli", runs: -4, distinct_callers: "2" }] });
    expect(s.daily[0]).toEqual({ day: "2026-12-29", client: "cli", runs: 0, distinct_callers: 0 });
  });
});

describe("aggregates", () => {
  const s = parseStats(sample);

  it("sums runs per client, largest first", () => {
    expect(runsByClient(s.daily)).toEqual([
      { client: "cli", runs: 6 },
      { client: "action", runs: 3 },
    ]);
  });

  it("sums per day, oldest first", () => {
    expect(dailyTotals(s.daily)).toEqual([
      { day: "2026-12-28", runs: 1, distinct_callers: 1 },
      { day: "2026-12-29", runs: 8, distinct_callers: 3 },
    ]);
    expect(totalRuns(s.daily)).toBe(9);
  });

  it("fills a fixed window of days with zeros", () => {
    const filled = fillDays(dailyTotals(s.daily), "2026-12-30", 4);
    expect(filled.map((d) => [d.day, d.runs])).toEqual([
      ["2026-12-27", 0],
      ["2026-12-28", 1],
      ["2026-12-29", 8],
      ["2026-12-30", 0],
    ]);
    expect(fillDays([], "bad", 3)).toEqual([]);
    expect(fillDays([], "2026-01-01", 0)).toEqual([]);
  });

  it("recognises development versions", () => {
    expect(isDevVersion("0.0.0-smoketest")).toBe(true);
    expect(isDevVersion("0.2.0-dev")).toBe(true);
    expect(isDevVersion("")).toBe(true);
    expect(isDevVersion("0.2.0")).toBe(false);
  });
});

describe("fetchPublicStats", () => {
  it("returns parsed stats on 200", async () => {
    const f = vi.fn().mockResolvedValue(new Response(JSON.stringify(sample), { status: 200 }));
    const r = await fetchPublicStats("https://example.test/v1/stats", f);
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.stats.versions_30d).toHaveLength(1);
    expect(f).toHaveBeenCalledWith("https://example.test/v1/stats", expect.objectContaining({ next: { revalidate: 3600 } }));
  });

  it("reports HTTP errors without throwing", async () => {
    const f = vi.fn().mockResolvedValue(new Response("down", { status: 503 }));
    expect(await fetchPublicStats("https://example.test", f)).toEqual({
      ok: false,
      error: "The stats service answered 503.",
    });
  });

  it("reports network failures without throwing", async () => {
    const f = vi.fn().mockRejectedValue(new TypeError("fetch failed"));
    const r = await fetchPublicStats("https://example.test", f);
    expect(r.ok).toBe(false);
  });
});
