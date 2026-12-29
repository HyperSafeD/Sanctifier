#!/usr/bin/env node
// Check that the browser engine in frontend/public/wasm reports exactly what the
// CLI reports, for every contract and CLI fixture in the repository.
//
// Usage: node scripts/check-wasm-parity.mjs <path-to-sanctifier-binary>
import { execFile } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const cli = process.argv[2] && path.resolve(process.argv[2]);
if (!cli) {
  console.error("Usage: node scripts/check-wasm-parity.mjs <path-to-sanctifier-binary>");
  process.exit(2);
}

const wasmDir = path.join(root, "frontend/public/wasm");
// The glue is an ES module, but no package.json next to it says so.
const glue = readFileSync(path.join(wasmDir, "sanctifier_wasm.js"));
const engine = await import(`data:text/javascript;base64,${glue.toString("base64")}`);
engine.initSync({ module: readFileSync(path.join(wasmDir, "sanctifier_wasm_bg.wasm")) });

function rustFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return entry.name === "target" ? [] : rustFiles(full);
    return entry.name.endsWith(".rs") ? [full] : [];
  });
}

const run = promisify(execFile);

async function runCli(file) {
  const args = ["analyze", file, "--format", "json", "--timeout", "0"];
  try {
    return (await run(cli, args, { maxBuffer: 1 << 28 })).stdout;
  } catch (error) {
    // Exit code 1 means findings were reported.
    if (error.code === 1 && error.stdout) return error.stdout;
    throw error;
  }
}

const fields = (v) => [v.rule_name, v.severity, v.message, v.location, v.suggestion ?? null];

let findings = 0;
const failures = [];

async function compare(file) {
  const source = readFileSync(file, "utf8");
  if (!source.trim()) return;
  const name = path.relative(root, file);
  try {
    const expected = JSON.parse(await runCli(file));
    const actual = engine.scan(source);
    if (actual.error_code) throw new Error(actual.message);
    const same =
      JSON.stringify(expected.rule_violations.map(fields)) ===
        JSON.stringify(actual.findings.map(fields)) &&
      expected.parse_errors.length > 0 === Boolean(actual.parse_error);
    if (!same) throw new Error("the CLI and the browser engine disagree");
    findings += actual.findings.length;
  } catch (error) {
    failures.push(`${name}: ${error.message}`);
  }
}

const files = ["contracts", "tooling/sanctifier-cli/tests/fixtures"].flatMap((dir) =>
  rustFiles(path.join(root, dir)),
);
const queue = [...files];
await Promise.all(
  Array.from({ length: 4 }, async () => {
    while (queue.length) await compare(queue.pop());
  }),
);

if (failures.length || !findings) {
  console.error(failures.join("\n") || "No findings were compared.");
  process.exit(1);
}
console.log(`${files.length} files, ${findings} findings: the browser engine matches the CLI.`);
