import { NextResponse, type NextRequest } from "next/server";
import { buildCsp, cspHeaderName } from "./lib/csp";

/** Give every page request its own CSP nonce. */
export function proxy(request: NextRequest) {
  const nonce = btoa(crypto.randomUUID());
  const csp = buildCsp({ nonce, isDev: process.env.NODE_ENV === "development" });

  // Next.js reads the nonce back from the request's CSP header while rendering.
  const headers = new Headers(request.headers);
  headers.set("x-nonce", nonce);
  headers.set("Content-Security-Policy", csp);

  const response = NextResponse.next({ request: { headers } });
  response.headers.set(cspHeaderName(), csp);
  return response;
}

export const config = {
  matcher: ["/((?!api/|_next/static|_next/image|wasm/|metrics$|favicon.ico|.*\\.svg$).*)"],
};
