import Link from "next/link";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { LiveScan } from "./components/home/LiveScan";
import { CountUp } from "./components/motion/CountUp";
import { Reveal } from "./components/motion/Reveal";
import { Spotlight } from "./components/motion/Spotlight";

export default function Home() {
  return (
    <ErrorBoundary>
      <HomeContent />
    </ErrorBoundary>
  );
}

/** Bug classes the default rule set detects today (tooling/sanctifier-core/src/rules). */
const DETECTS = [
  "Missing require_auth",
  "Integer overflow & underflow",
  "Reentrancy",
  "Unchecked external calls",
  "Missing TTL extension",
  "Storage key collisions",
  "Unsafe randomness",
  "Panics & unwrap",
  "ZK verifier bypass",
  "Missing nullifiers",
  "Unprotected verifying-key rotation",
  "Timestamp as randomness",
  "Raw invoke_contract",
  "transfer_from without allowance",
];

const HEADLINE = ["Find", "the", "bug", "before"];

const FEATURES = [
  {
    title: "Reads the code, no build needed",
    body: "Rules walk the Rust syntax tree of your Soroban contract, so you get findings in milliseconds, without compiling or deploying anything.",
    accent: "emerald",
    icon: <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />,
  },
  {
    title: "Your code stays on your machine",
    body: "The scanner on this site is the engine compiled to WebAssembly. It runs in a worker in your tab, and nothing is uploaded.",
    accent: "sky",
    icon: (
      <>
        <rect x="3" y="11" width="18" height="11" rx="2" />
        <path d="M7 11V7a5 5 0 0 1 10 0v4" />
      </>
    ),
  },
  {
    title: "Built for what Soroban adds",
    body: "Auth gaps, TTL and archival, storage layout, and ZK verifier checks for the BN254 and Poseidon host functions.",
    accent: "fuchsia",
    icon: <path d="M13 2 3 14h9l-1 8 10-12h-9l1-8z" />,
  },
] as const;

const ACCENT: Record<string, { ring: string; icon: string; glow: string }> = {
  emerald: { ring: "group-hover:border-emerald-500/40", icon: "bg-emerald-500/10 text-emerald-500", glow: "rgba(16,185,129,0.18)" },
  sky: { ring: "group-hover:border-sky-500/40", icon: "bg-sky-500/10 text-sky-500", glow: "rgba(14,165,233,0.18)" },
  fuchsia: { ring: "group-hover:border-fuchsia-500/40", icon: "bg-fuchsia-500/10 text-fuchsia-500", glow: "rgba(217,70,239,0.18)" },
};

const STEPS = [
  { n: "01", title: "Drop in a .rs file", body: "Drag a contract onto the scanner, or paste one into the playground." },
  { n: "02", title: "The engine runs locally", body: "WebAssembly in a Web Worker, the same rules as the CLI." },
  { n: "03", title: "Fix with line-level findings", body: "Each finding has a code, a severity, the line, and how to fix it." },
];

function HomeContent() {
  return (
    <Spotlight className="home relative min-h-[calc(100vh-64px)] overflow-hidden bg-white font-sans dark:bg-zinc-950">
      {/* Background: drifting aurora + grid that lights up under the cursor */}
      <div className="pointer-events-none absolute inset-0 z-0 overflow-hidden" aria-hidden="true">
        <div className="aurora aurora-a" />
        <div className="aurora aurora-b" />
        <div className="aurora aurora-c" />
        <div className="grid-bg absolute inset-0" />
        <div className="grid-spot absolute inset-0" />
      </div>

      <main className="relative z-10 mx-auto flex w-full max-w-7xl flex-col items-center px-6 pb-28 pt-16 md:pt-24">
        {/* Hero */}
        <section className="grid w-full grid-cols-[minmax(0,1fr)] items-center gap-14 lg:grid-cols-[minmax(0,1.05fr)_minmax(0,1fr)]">
          <div className="min-w-0 text-center lg:text-left">
            <div className="rise inline-flex items-center rounded-full border border-emerald-500/25 bg-emerald-500/5 px-3 py-1 text-sm font-medium text-emerald-700 backdrop-blur-sm dark:text-emerald-300">
              <span className="relative mr-2 flex h-2 w-2">
                <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-75" />
                <span className="relative inline-flex h-2 w-2 rounded-full bg-emerald-500" />
              </span>
              Open source · runs in your browser
            </div>

            <h1 className="mt-6 text-5xl font-extrabold leading-[1.05] tracking-tight text-zinc-900 dark:text-zinc-50 md:text-7xl">
              {HEADLINE.map((w, i) => (
                <span key={w} className="word-rise mr-[0.25em] inline-block" style={{ animationDelay: `${120 + i * 90}ms` }}>
                  {w}
                </span>
              ))}
              <br />
              <span className="word-rise inline-block" style={{ animationDelay: `${120 + HEADLINE.length * 90}ms` }}>
                <span className="gradient-pan bg-gradient-to-r from-emerald-500 via-sky-500 to-fuchsia-500 bg-clip-text text-transparent">
                  mainnet does.
                </span>
              </span>
            </h1>

            <p className="rise mx-auto mt-6 max-w-xl text-lg leading-relaxed text-zinc-600 dark:text-zinc-400 md:text-xl lg:mx-0" style={{ animationDelay: "650ms" }}>
              Sanctifier is a security scanner for Soroban smart contracts on Stellar. It flags missing auth, overflows,
              storage and TTL mistakes, and ZK verifier gaps, with the exact line and a fix.
            </p>

            <div className="rise mt-9 flex flex-col items-center gap-4 sm:flex-row sm:justify-center lg:justify-start" style={{ animationDelay: "800ms" }}>
              <Link
                href="/scan"
                className="cta group relative w-full overflow-hidden rounded-2xl bg-zinc-900 px-8 py-4 font-bold text-white shadow-xl shadow-emerald-500/20 transition-transform hover:-translate-y-0.5 active:translate-y-0 dark:bg-zinc-50 dark:text-zinc-900 sm:w-auto"
              >
                <span className="shimmer" aria-hidden="true" />
                <span className="relative z-10 flex items-center justify-center gap-2">
                  Scan a contract
                  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" className="transition-transform group-hover:translate-x-1" aria-hidden="true"><path d="M5 12h14" /><path d="m12 5 7 7-7 7" /></svg>
                </span>
              </Link>
              <Link
                href="/playground"
                className="w-full rounded-2xl border border-zinc-200 bg-white/60 px-8 py-4 font-bold text-zinc-900 backdrop-blur-md transition hover:border-zinc-300 hover:bg-zinc-100 dark:border-zinc-800 dark:bg-zinc-900/60 dark:text-zinc-50 dark:hover:border-zinc-700 dark:hover:bg-zinc-800 sm:w-auto"
              >
                Try the playground
              </Link>
            </div>
          </div>

          <div className="rise flex min-w-0 justify-center lg:justify-end" style={{ animationDelay: "350ms" }}>
            <LiveScan />
          </div>
        </section>

        {/* What it catches */}
        <section className="mt-24 w-full" aria-label="What Sanctifier detects">
          <p className="mb-5 text-center text-xs font-semibold uppercase tracking-[0.2em] text-zinc-500">What it catches</p>
          <div className="marquee relative overflow-hidden">
            <div className="marquee-track flex w-max gap-3">
              {[...DETECTS, ...DETECTS].map((d, i) => (
                <span
                  key={i}
                  aria-hidden={i >= DETECTS.length ? "true" : undefined}
                  className="whitespace-nowrap rounded-full border border-zinc-200 bg-white/70 px-4 py-2 text-sm text-zinc-700 backdrop-blur dark:border-zinc-800 dark:bg-zinc-900/70 dark:text-zinc-300"
                >
                  {d}
                </span>
              ))}
            </div>
          </div>
        </section>

        {/* Numbers */}
        <section className="mt-20 grid w-full grid-cols-1 gap-4 sm:grid-cols-3" aria-label="At a glance">
          {[
            { big: <CountUp to={35} suffix="+" />, label: "detection rules in the default set" },
            { big: <span>0&nbsp;bytes</span>, label: "of your code uploaded by the web scanner" },
            { big: <span>Apache-2.0</span>, label: "open source on GitHub" },
          ].map((s, i) => (
            <Reveal key={s.label} delay={i * 120}>
              <div className="rounded-2xl border border-zinc-200 bg-white/60 p-6 text-center backdrop-blur dark:border-zinc-800 dark:bg-zinc-900/60">
                <div className="bg-gradient-to-r from-emerald-500 to-sky-500 bg-clip-text text-4xl font-extrabold text-transparent">{s.big}</div>
                <p className="mt-2 text-sm text-zinc-600 dark:text-zinc-400">{s.label}</p>
              </div>
            </Reveal>
          ))}
        </section>

        {/* Features */}
        <section className="mt-24 grid w-full grid-cols-1 gap-6 md:grid-cols-3">
          {FEATURES.map((f, i) => (
            <Reveal key={f.title} delay={i * 140}>
              <Spotlight className="group h-full rounded-3xl">
                <div
                  className={`card-spot relative h-full rounded-3xl border border-zinc-200 bg-white/60 p-8 backdrop-blur-sm transition-colors dark:border-zinc-800 dark:bg-zinc-900/60 ${ACCENT[f.accent].ring}`}
                  style={{ "--spot": ACCENT[f.accent].glow } as React.CSSProperties}
                >
                  <div className={`mb-6 flex h-12 w-12 items-center justify-center rounded-2xl transition-transform duration-300 group-hover:-rotate-6 group-hover:scale-110 ${ACCENT[f.accent].icon}`}>
                    <svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{f.icon}</svg>
                  </div>
                  <h3 className="mb-3 text-xl font-bold text-zinc-900 dark:text-zinc-50">{f.title}</h3>
                  <p className="leading-relaxed text-zinc-600 dark:text-zinc-400">{f.body}</p>
                </div>
              </Spotlight>
            </Reveal>
          ))}
        </section>

        {/* How it works */}
        <section className="mt-28 w-full">
          <Reveal>
            <h2 className="text-center text-3xl font-bold text-zinc-900 dark:text-zinc-50">Three steps, all in your tab</h2>
          </Reveal>
          <Reveal className="relative mt-12">
            <div className="draw-line absolute left-[16.6%] right-[16.6%] top-7 hidden h-px md:block" aria-hidden="true" />
            <ol className="relative grid grid-cols-1 gap-10 md:grid-cols-3">
              {STEPS.map((s, i) => (
                <li key={s.n} className="step-pop text-center" style={{ animationDelay: `${200 + i * 220}ms` }}>
                  <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl border border-emerald-500/30 bg-white font-mono text-sm font-bold text-emerald-600 shadow-lg shadow-emerald-500/10 dark:bg-zinc-900 dark:text-emerald-300">
                    {s.n}
                  </div>
                  <h3 className="mt-5 text-lg font-semibold text-zinc-900 dark:text-zinc-50">{s.title}</h3>
                  <p className="mx-auto mt-2 max-w-xs text-sm leading-relaxed text-zinc-600 dark:text-zinc-400">{s.body}</p>
                </li>
              ))}
            </ol>
          </Reveal>
        </section>

        {/* CTA */}
        <Reveal className="mt-32 w-full">
          <div className="relative overflow-hidden rounded-3xl border border-zinc-200 px-6 py-16 text-center dark:border-zinc-800">
            <div className="gradient-pan absolute inset-0 bg-gradient-to-r from-emerald-500/15 via-sky-500/15 to-fuchsia-500/15" aria-hidden="true" />
            <div className="relative space-y-6">
              <h2 className="text-3xl font-bold text-zinc-900 dark:text-zinc-50 md:text-4xl">Scan your contract before your users do.</h2>
              <p className="text-zinc-600 dark:text-zinc-400">Free, open source, and nothing leaves your browser.</p>
              <Link
                href="/scan"
                className="cta group relative inline-flex h-12 items-center justify-center overflow-hidden rounded-xl bg-zinc-900 px-8 text-sm font-bold text-white transition-transform hover:-translate-y-0.5 dark:bg-zinc-50 dark:text-zinc-900"
              >
                <span className="shimmer" aria-hidden="true" />
                <span className="relative z-10">Launch the scanner</span>
              </Link>
            </div>
          </div>
        </Reveal>
      </main>
    </Spotlight>
  );
}
