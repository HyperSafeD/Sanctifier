import type { Finding } from "../types";
import { normalizeReport, transformReport } from "./transform";

/**
 * In-browser analysis. The engine is the same Rust rule registry the CLI runs,
 * compiled to WebAssembly (see scripts/build-browser-wasm.sh) and executed in a
 * Web Worker. The contract source never leaves the page.
 */

export interface EngineReport {
  schema_version: string;
  sanctifier_version: string;
  findings: unknown[];
  parse_error?: string;
}

type WorkerReply =
  | { ok: true; report: EngineReport | { error_code: string; message: string } | null }
  | { ok: false; error: string };

export const MAX_SOURCE_BYTES = 250 * 1024;
const TIMEOUT_MS = 30_000;
const ENGINE_FAILURE =
  "The analysis engine stopped unexpectedly on this contract. Try the sanctifier CLI instead.";

function runInWorker(source: string): Promise<WorkerReply> {
  return new Promise((resolve, reject) => {
    const worker = new Worker("/wasm/worker.js", { type: "module" });
    const finish = (settle: () => void) => {
      clearTimeout(timer);
      worker.terminate();
      settle();
    };
    const timer = setTimeout(
      () => finish(() => reject(new Error("Analysis timed out. Please try with a smaller contract."))),
      TIMEOUT_MS,
    );
    worker.onmessage = (event: MessageEvent<WorkerReply>) => finish(() => resolve(event.data));
    worker.onerror = () => finish(() => reject(new Error(ENGINE_FAILURE)));
    worker.postMessage({ source });
  });
}

/** Analyse contract source and return the engine's report. Throws a user-readable error. */
export async function analyzeSource(source: string): Promise<EngineReport> {
  if (!source.trim()) throw new Error("The contract is empty.");
  if (new TextEncoder().encode(source).length > MAX_SOURCE_BYTES) {
    throw new Error(`Source exceeds limit of ${MAX_SOURCE_BYTES / 1024} KB.`);
  }
  if (!/soroban[_-]sdk/.test(source)) {
    throw new Error("Source is not a Soroban contract (missing soroban-sdk import).");
  }

  const reply = await runInWorker(source);
  if (!reply.ok) throw new Error(ENGINE_FAILURE);
  if (!reply.report) throw new Error(ENGINE_FAILURE);
  if ("error_code" in reply.report) throw new Error(reply.report.message);
  if (reply.report.parse_error) {
    throw new Error(`Could not parse this file as Rust: ${reply.report.parse_error}`);
  }
  return reply.report;
}

/** Analyse contract source and return findings ready for display. */
export async function analyzeToFindings(source: string): Promise<Finding[]> {
  return transformReport(normalizeReport(await analyzeSource(source)));
}
