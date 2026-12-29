import { readFileSync } from "fs";
import path from "path";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { analyzeSource, analyzeToFindings, MAX_SOURCE_BYTES } from "../app/lib/browser-analyzer";
import { normalizeReport, transformReport } from "../app/lib/transform";

// The committed build that the site serves, not a mock.
const wasmDir = path.resolve(__dirname, "../public/wasm");
const fixture = (name: string) =>
  readFileSync(path.resolve(__dirname, "../../contracts/fixtures", name), "utf8");

let scan: (source: string) => unknown;

beforeAll(async () => {
  const engine = await import(/* @vite-ignore */ path.join(wasmDir, "sanctifier_wasm.js"));
  engine.initSync({ module: readFileSync(path.join(wasmDir, "sanctifier_wasm_bg.wasm")) });
  scan = engine.scan;
});

/** Stands in for the browser's Worker, running the real engine. */
function stubWorker(behaviour?: "hang" | "crash") {
  const terminate = vi.fn();
  vi.stubGlobal(
    "Worker",
    class {
      onmessage: ((event: { data: unknown }) => void) | null = null;
      onerror: (() => void) | null = null;
      terminate = terminate;
      postMessage({ source }: { source: string }) {
        if (behaviour === "hang") return;
        queueMicrotask(() =>
          behaviour === "crash"
            ? this.onmessage?.({ data: { ok: false, error: "unreachable" } })
            : this.onmessage?.({ data: { ok: true, report: scan(source) } }),
        );
      }
    },
  );
  return terminate;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("in-browser engine", () => {
  it("returns displayable findings for a vulnerable contract", async () => {
    const terminate = stubWorker();
    const findings = await analyzeToFindings(fixture("auth_gap_contract.rs"));

    expect(Array.isArray(findings)).toBe(true);
    expect(findings.find((f) => f.code === "S001")).toMatchObject({ severity: "critical" });
    expect(new Set(findings.map((f) => f.id)).size).toBe(findings.length);
    expect(terminate).toHaveBeenCalledOnce();
  });

  it("runs the ZK rules", async () => {
    stubWorker();
    const findings = await analyzeToFindings(
      fixture("finding-codes/z004_unverified_trusted_setup.rs"),
    );
    expect(findings.map((f) => f.code)).toContain("Z004");
  });

  it("explains input it cannot analyse", async () => {
    stubWorker();
    await expect(analyzeSource("  ")).rejects.toThrow("empty");
    await expect(analyzeSource("fn main() {}")).rejects.toThrow("not a Soroban contract");
    await expect(analyzeSource("use soroban_sdk; fn broken( {")).rejects.toThrow("Could not parse");
    await expect(
      analyzeSource(`use soroban_sdk;${" ".repeat(MAX_SOURCE_BYTES)}`),
    ).rejects.toThrow("250 KB");
  });

  it("stops the worker when the engine crashes or hangs", async () => {
    const crashed = stubWorker("crash");
    await expect(analyzeSource("use soroban_sdk;")).rejects.toThrow("stopped unexpectedly");
    expect(crashed).toHaveBeenCalledOnce();

    vi.useFakeTimers();
    const hung = stubWorker("hang");
    const pending = expect(analyzeSource("use soroban_sdk;")).rejects.toThrow("timed out");
    await vi.advanceTimersByTimeAsync(30_000);
    await pending;
    expect(hung).toHaveBeenCalledOnce();
  });
});

describe("CLI JSON reports", () => {
  it("become findings, and normalising twice changes nothing", () => {
    const violation = {
      file: "src/lib.rs",
      rule: "auth_gap",
      rule_name: "auth_gap",
      severity: "Critical",
      message: "Missing auth",
      location: "transfer:12",
      suggestion: null,
    };
    const report = normalizeReport({ findings: [violation], rule_violations: [violation] });
    expect(normalizeReport(report)).toEqual(report);

    const findings = transformReport(report);
    expect(findings).toHaveLength(1);
    expect(findings[0]).toMatchObject({
      severity: "critical",
      category: "Auth gap",
      title: "Missing auth",
      line: 12,
    });
  });
});
