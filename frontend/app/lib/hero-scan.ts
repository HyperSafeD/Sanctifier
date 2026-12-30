// Data and helpers for the live scan on the home page.
//
// The hero runs the real browser engine (analyzeToFindings) on HERO_CONTRACT.
// If the engine cannot load, it replays RECORDED_FINDINGS, the engine's own
// output for this contract (checked by hero-scan.test.ts against the line
// numbers below), and says so on screen.

import type { Finding, Severity } from "../types";

export const HERO_FILE = "sample_vault.rs";

export const HERO_CONTRACT = `#![no_std]
use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub struct SampleVault;

#[contractimpl]
impl SampleVault {
    // Missing caller.require_auth(): anyone can withdraw.
    pub fn withdraw(env: Env, caller: Address, amount: i128) {
        let balance: i128 = env.storage().instance().get(&caller).unwrap();
        env.storage().instance().set(&caller, &(balance - amount));
    }
}`;

export interface HeroFinding {
  code: string;
  severity: Severity;
  title: string;
  line: number;
}

/**
 * The engine's own output for HERO_CONTRACT, recorded on 2026-12-30 from
 * /terminal on sanctifier.vercel.app, after toHeroFindings (S026 fires twice on
 * line 12, for `caller` and `balance`, and is shown once).
 */
export const RECORDED_FINDINGS: HeroFinding[] = [
  { code: "S001", severity: "critical", title: "Function 'withdraw' performs privileged storage mutations without authentication.", line: 10 },
  { code: "S002", severity: "medium", title: "Use of 'unwrap' can cause contract failure", line: 10 },
  { code: "SHADOW_STORAGE", severity: "medium", title: "Function 'withdraw' modifies storage without emitting events.", line: 10 },
  { code: "S003", severity: "medium", title: "Unchecked '-' operation in 'withdraw': possible underflow causing incorrect balances", line: 12 },
  { code: "S026", severity: "medium", title: "Function 'withdraw': tainted variable 'caller' reaches 'set' sink without prior require_auth", line: 12 },
];

const SEVERITY_ORDER: Record<Severity, number> = { critical: 0, high: 1, medium: 2, low: 3 };

/**
 * The source line a finding points at. Uses the engine's line when present,
 * else a `name:line` location, else the line that declares the function named
 * in the location, else the first line.
 */
export function findingLine(f: Pick<Finding, "line" | "location">, source = HERO_CONTRACT): number {
  const total = source.split("\n").length;
  const clamp = (n: number) => Math.min(Math.max(1, n), total);
  if (typeof f.line === "number" && f.line > 0) return clamp(f.line);
  const m = /:(\d+)\s*$/.exec(f.location ?? "");
  if (m) return clamp(Number(m[1]));
  const fn = (f.location ?? "").split(":")[0].trim();
  if (fn) {
    const idx = source.split("\n").findIndex((l) => new RegExp(`\\bfn\\s+${fn}\\b`).test(l));
    if (idx >= 0) return idx + 1;
  }
  return 1;
}

/** Engine findings → hero chips: one per code and line, most severe first. */
export function toHeroFindings(findings: Finding[], source = HERO_CONTRACT): HeroFinding[] {
  const seen = new Set<string>();
  const out: HeroFinding[] = [];
  for (const f of findings) {
    const line = findingLine(f, source);
    const key = `${f.code}@${line}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({ code: f.code, severity: f.severity, title: f.title, line });
  }
  return out.sort((a, b) => SEVERITY_ORDER[a.severity] - SEVERITY_ORDER[b.severity] || a.line - b.line);
}

export const SEVERITY_STYLE: Record<Severity, { chip: string; line: string; dot: string }> = {
  critical: {
    chip: "border-red-500/40 bg-red-500/10 text-red-300",
    line: "bg-red-500/15 shadow-[inset_3px_0_0_0_rgb(239_68_68)]",
    dot: "bg-red-500",
  },
  high: {
    chip: "border-orange-500/40 bg-orange-500/10 text-orange-300",
    line: "bg-orange-500/10 shadow-[inset_3px_0_0_0_rgb(249_115_22)]",
    dot: "bg-orange-500",
  },
  medium: {
    chip: "border-amber-400/40 bg-amber-400/10 text-amber-200",
    line: "bg-amber-400/10 shadow-[inset_3px_0_0_0_rgb(251_191_36)]",
    dot: "bg-amber-400",
  },
  low: {
    chip: "border-sky-400/40 bg-sky-400/10 text-sky-200",
    line: "bg-sky-400/10 shadow-[inset_3px_0_0_0_rgb(56_189_248)]",
    dot: "bg-sky-400",
  },
};
