import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { NextRequest } from "next/server";
import { GET, POST } from "./route";

const BASE = "http://localhost/api/recent-findings";
const KEY = { "x-api-key": "test-key" };

function post(findings: unknown[], headers: Record<string, string>) {
  return POST(
    new NextRequest(BASE, {
      method: "POST",
      headers: { "Content-Type": "application/json", ...headers },
      body: JSON.stringify({ findings }),
    }),
  );
}

describe("/api/recent-findings", () => {
  beforeEach(() => vi.stubEnv("API_KEYS", "other-key, test-key"));
  afterEach(() => vi.unstubAllEnvs());

  it("clamps a client-supplied limit of 10000 to the server maximum", async () => {
    await post(Array.from({ length: 150 }, (_, i) => ({ id: i })), KEY);

    const res = await GET(new NextRequest(`${BASE}?limit=10000`, { headers: KEY }));
    const body = await res.json();

    expect(body.status).toBe("ok");
    expect(body.count).toBe(100);
    expect(body.findings).toHaveLength(100);
    expect(body.total_available).toBe(150);
  });

  it("rejects reads and writes without a valid key", async () => {
    expect((await post([{ title: "forged" }], {})).status).toBe(401);
    expect((await post([{ title: "forged" }], { "x-api-key": "wrong" })).status).toBe(401);
    expect((await GET(new NextRequest(BASE))).status).toBe(401);
  });

  it("lets nobody in when no keys are configured", async () => {
    vi.stubEnv("API_KEYS", "");
    expect((await post([], KEY)).status).toBe(401);
    expect((await GET(new NextRequest(BASE, { headers: KEY }))).status).toBe(401);
  });
});
