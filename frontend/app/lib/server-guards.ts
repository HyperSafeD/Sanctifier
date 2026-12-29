import "server-only";

import { timingSafeEqual } from "crypto";

/**
 * Server-side analysis runs a native binary, so it is off unless the operator
 * points SANCTIFIER_BIN at one. The web app itself does not need it: pages
 * analyse contracts in the browser.
 */
export function serverAnalysisEnabled(): boolean {
  return Boolean(process.env.SANCTIFIER_BIN?.trim());
}

export function serverAnalysisDisabledResponse(): Response {
  return Response.json(
    { error: "Server-side analysis is not enabled on this deployment. Use /scan, which runs in your browser." },
    { status: 503 },
  );
}

function configuredApiKeys(): string[] {
  return (process.env.API_KEYS ?? "")
    .split(",")
    .map((key) => key.trim())
    .filter(Boolean);
}

export function apiKeysConfigured(): boolean {
  return configuredApiKeys().length > 0;
}

/** Return the caller's API key if it is a configured one. No keys configured means nobody is let in. */
export function authenticateApiKey(request: Request): string | null {
  const provided = (
    request.headers.get("x-api-key") ??
    request.headers.get("authorization")?.replace(/^Bearer\s+/i, "") ??
    ""
  ).trim();
  if (!provided) return null;

  const given = Buffer.from(provided);
  const match = configuredApiKeys().some((key) => {
    const expected = Buffer.from(key);
    return expected.length === given.length && timingSafeEqual(expected, given);
  });
  return match ? provided : null;
}

/**
 * Client address for rate limiting. Any header can be forged by a direct
 * caller, so only use one that the platform's own proxy overwrites: Vercel's,
 * or the one named by TRUSTED_IP_HEADER. Otherwise every caller shares one limit.
 */
export function clientAddress(request: Request): string {
  const header = process.env.VERCEL
    ? "x-vercel-forwarded-for"
    : process.env.TRUSTED_IP_HEADER?.trim();
  const value = header ? request.headers.get(header) : null;
  // In a list, the last entry is the one the nearest proxy added.
  return value?.split(",").at(-1)?.trim() || "unknown";
}
