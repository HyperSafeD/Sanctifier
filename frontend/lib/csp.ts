/**
 * Content-Security-Policy for the whole app.
 *
 * Pages get a per-request nonce (see proxy.ts), which Next.js applies to its own
 * inline scripts. Without it those scripts are blocked and no page hydrates.
 * Everything else (API routes, static files, the analysis worker) gets the same
 * policy without a nonce from next.config.ts.
 */
export function buildCsp({ nonce, isDev = false }: { nonce?: string; isDev?: boolean } = {}): string {
  const script = ["'self'", "'wasm-unsafe-eval'"];
  if (nonce) script.push(`'nonce-${nonce}'`, "'strict-dynamic'");
  // React and Turbopack need eval in development only.
  if (isDev) script.push("'unsafe-eval'");

  // A nonce makes browsers ignore 'unsafe-inline', so development uses one or the other.
  const style = isDev ? "'self' 'unsafe-inline'" : nonce ? `'self' 'nonce-${nonce}'` : "'self'";

  return [
    "default-src 'self'",
    `script-src ${script.join(" ")}`,
    `style-src ${style}`,
    // React renders style={{...}} props (chart widths, shiki colours) as attributes,
    // which nonces cannot cover. This does not allow <style> elements.
    "style-src-attr 'unsafe-inline'",
    "worker-src 'self'",
    "img-src 'self' data: https:",
    "font-src 'self' data:",
    `connect-src 'self'${isDev ? " ws:" : ""}`,
    "object-src 'none'",
    "frame-ancestors 'none'",
    "base-uri 'self'",
    "form-action 'self'",
  ].join("; ");
}

export function cspHeaderName(): string {
  return process.env.CSP_REPORT_ONLY === "1"
    ? "Content-Security-Policy-Report-Only"
    : "Content-Security-Policy";
}
