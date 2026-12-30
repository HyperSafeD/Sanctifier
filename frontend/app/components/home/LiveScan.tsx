"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";
import { analyzeToFindings } from "../../lib/browser-analyzer";
import {
  HERO_CONTRACT,
  HERO_FILE,
  RECORDED_FINDINGS,
  SEVERITY_STYLE,
  toHeroFindings,
  type HeroFinding,
} from "../../lib/hero-scan";
import { Spotlight } from "../motion/Spotlight";
import { useReducedMotion } from "../motion/useReducedMotion";

type Phase = "idle" | "scanning" | "revealing" | "done";
type Source = { kind: "live"; ms: number } | { kind: "recorded" };

const LINES = HERO_CONTRACT.split("\n");
const SWEEP_MS = 1600;
const STEP_MS = 420;

/** Light Rust highlighting for the fixed sample, no dependency needed. */
function highlight(line: string): React.ReactNode {
  if (/^\s*\/\//.test(line)) return <span className="text-zinc-500 italic">{line}</span>;
  const parts = line.split(/(\b(?:pub|fn|impl|let|use|struct|mut)\b|#!?\[[^\]]*\]|&|\b(?:Env|Address|i128)\b)/g);
  return parts.map((p, i) => {
    if (/^(pub|fn|impl|let|use|struct|mut)$/.test(p)) return <span key={i} className="text-fuchsia-400">{p}</span>;
    if (/^#!?\[/.test(p)) return <span key={i} className="text-zinc-500">{p}</span>;
    if (/^(Env|Address|i128)$/.test(p)) return <span key={i} className="text-sky-300">{p}</span>;
    return <span key={i}>{p}</span>;
  });
}

export function LiveScan() {
  const reduced = useReducedMotion();
  const root = useRef<HTMLDivElement>(null);
  const [phase, setPhase] = useState<Phase>("idle");
  const [findings, setFindings] = useState<HeroFinding[]>([]);
  const [shown, setShown] = useState(0);
  const [source, setSource] = useState<Source | null>(null);
  const started = useRef(false);
  const timers = useRef<number[]>([]);

  const clearTimers = () => {
    timers.current.forEach((t) => window.clearTimeout(t));
    timers.current = [];
  };

  const reveal = useCallback(
    (list: HeroFinding[]) => {
      setFindings(list);
      if (reduced) {
        setShown(list.length);
        setPhase("done");
        return;
      }
      setPhase("revealing");
      setShown(0);
      list.forEach((_, i) => {
        timers.current.push(window.setTimeout(() => setShown(i + 1), (i + 1) * STEP_MS));
      });
      timers.current.push(window.setTimeout(() => setPhase("done"), (list.length + 1) * STEP_MS));
    },
    [reduced],
  );

  const run = useCallback(async () => {
    clearTimers();
    setShown(0);
    setPhase("scanning");
    const sweep = new Promise((r) => window.setTimeout(r, reduced ? 0 : SWEEP_MS));
    const t0 = performance.now();
    let list: HeroFinding[];
    let src: Source;
    try {
      const found = await Promise.race([
        analyzeToFindings(HERO_CONTRACT),
        new Promise<never>((_, reject) => window.setTimeout(() => reject(new Error("slow")), 8000)),
      ]);
      src = { kind: "live", ms: Math.max(1, Math.round(performance.now() - t0)) };
      list = toHeroFindings(found);
      if (list.length === 0) throw new Error("empty");
    } catch {
      src = { kind: "recorded" };
      list = RECORDED_FINDINGS;
    }
    await sweep;
    setSource(src);
    reveal(list);
  }, [reduced, reveal]);

  // Start when the card is on screen; the engine loads only then.
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    const start = () => {
      if (started.current) return;
      started.current = true;
      void run();
    };
    if (typeof IntersectionObserver === "undefined") {
      start();
      return;
    }
    const io = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        io.disconnect();
        start();
      }
    }, { threshold: 0.3 });
    io.observe(el);
    return () => {
      io.disconnect();
      clearTimers();
    };
  }, [run]);

  // Replay the reveal (not the engine) every few seconds while visible.
  useEffect(() => {
    if (phase !== "done" || reduced || findings.length === 0) return;
    const t = window.setTimeout(() => {
      setPhase("scanning");
      setShown(0);
      timers.current.push(window.setTimeout(() => reveal(findings), SWEEP_MS));
    }, 6000);
    return () => window.clearTimeout(t);
  }, [phase, reduced, findings, reveal]);

  const lit = new Map<number, HeroFinding>();
  findings.slice(0, shown).forEach((f) => {
    const prev = lit.get(f.line);
    if (!prev) lit.set(f.line, f);
  });
  const scanning = phase === "scanning";
  const status =
    phase === "idle"
      ? "waiting"
      : scanning
        ? "scanning…"
        : `${findings.length} findings`;

  return (
    <div ref={root} className="relative w-full min-w-0 max-w-xl">
      <div className="absolute -inset-6 rounded-[2rem] bg-gradient-to-tr from-emerald-500/25 via-sky-500/15 to-fuchsia-500/25 blur-2xl hero-glow" aria-hidden="true" />
      <Spotlight tilt={5} className="relative rounded-2xl">
        <div className="relative overflow-hidden rounded-2xl border border-white/10 bg-zinc-950/90 shadow-2xl shadow-emerald-500/10 backdrop-blur-xl">
          {/* window chrome */}
          <div className="flex items-center justify-between border-b border-white/5 px-4 py-2.5">
            <div className="flex items-center gap-1.5" aria-hidden="true">
              <span className="h-3 w-3 rounded-full bg-red-500/80" />
              <span className="h-3 w-3 rounded-full bg-amber-400/80" />
              <span className="h-3 w-3 rounded-full bg-emerald-500/80" />
            </div>
            <span className="font-mono text-xs text-zinc-400">{HERO_FILE}</span>
            <span
              className={`flex items-center gap-1.5 font-mono text-[11px] ${scanning ? "text-emerald-300" : "text-zinc-400"}`}
              aria-live="polite"
            >
              <span className={`h-1.5 w-1.5 rounded-full ${scanning ? "bg-emerald-400 animate-pulse" : findings.length ? "bg-red-400" : "bg-zinc-500"}`} />
              {status}
            </span>
          </div>

          {/* code */}
          <div className="custom-scrollbar relative overflow-x-auto overflow-y-hidden py-3 font-mono text-[12.5px] leading-6 text-zinc-200">
            {scanning && !reduced && <div className="scanline" aria-hidden="true" />}
            <div className="min-w-max">
            {LINES.map((line, i) => {
              const n = i + 1;
              const hit = lit.get(n);
              return (
                <div
                  key={n}
                  className={`flex pr-4 transition-colors duration-500 ${hit ? SEVERITY_STYLE[hit.severity].line : ""}`}
                >
                  <span className="w-10 shrink-0 select-none pr-3 text-right text-zinc-600">{n}</span>
                  <code className="whitespace-pre">{highlight(line) || " "}</code>
                </div>
              );
            })}
            </div>
          </div>

          {/* findings: fixed height for five chips and the note, so the card never jumps */}
          <div className="h-[228px] overflow-hidden border-t border-white/5 bg-black/30 px-4 py-3">
            <ul className="space-y-1.5" aria-label="Findings">
              {findings.slice(0, shown).map((f) => (
                <li
                  key={`${f.code}@${f.line}`}
                  className={`chip-in flex items-center gap-2 rounded-lg border px-2.5 py-1.5 text-xs ${SEVERITY_STYLE[f.severity].chip}`}
                >
                  <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${SEVERITY_STYLE[f.severity].dot}`} />
                  <span className="font-mono font-semibold">{f.code}</span>
                  <span className="truncate text-zinc-300">{f.title}</span>
                  <span className="ml-auto shrink-0 font-mono text-zinc-500">L{f.line}</span>
                </li>
              ))}
            </ul>
            {phase === "done" && source && (
              <p className="mt-2 text-[11px] text-zinc-500">
                {source.kind === "live"
                  ? `Real engine, ran in your browser in ${source.ms} ms. Nothing was uploaded.`
                  : "The engine didn't load, so this is a recording of its output for this contract."}{" "}
                <Link href="/terminal" className="underline decoration-zinc-600 hover:text-zinc-300">
                  Run it yourself
                </Link>
              </p>
            )}
          </div>
        </div>
      </Spotlight>
    </div>
  );
}
