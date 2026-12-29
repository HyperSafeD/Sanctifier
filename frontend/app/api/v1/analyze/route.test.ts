import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { NextRequest } from "next/server";
import * as childProcess from "child_process";
import { POST } from "./route";
import { GET as streamGET } from "../../analyze/stream/route";
import * as analyzeRoute from "../../analyze/route";

vi.mock("child_process");

function request(headers: Record<string, string> = {}) {
  return new NextRequest("http://localhost/api/v1/analyze", {
    method: "POST",
    headers: { "content-type": "application/json", ...headers },
    body: JSON.stringify({ source: "use soroban_sdk;" }),
  });
}

describe("/api/v1/analyze access", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.stubEnv("SANCTIFIER_BIN", "/usr/local/bin/sanctifier");
  });
  afterEach(() => {
    vi.unstubAllEnvs();
    expect(childProcess.spawn).not.toHaveBeenCalled();
  });

  it("does not accept arbitrary keys when API_KEYS is unset", async () => {
    vi.stubEnv("API_KEYS", "");
    expect((await POST(request({ "x-api-key": "anything" }))).status).toBe(503);
  });

  it("rejects a wrong or missing key", async () => {
    vi.stubEnv("API_KEYS", "right-key");
    expect((await POST(request())).status).toBe(401);
    expect((await POST(request({ "x-api-key": "wrong-key" }))).status).toBe(401);
  });

  it("is off when no binary is configured", async () => {
    vi.stubEnv("SANCTIFIER_BIN", "");
    vi.stubEnv("API_KEYS", "right-key");
    expect((await POST(request({ "x-api-key": "right-key" }))).status).toBe(503);
  });
});

describe("routes that analysed a caller-supplied server path", () => {
  it("are gone", async () => {
    vi.clearAllMocks();
    expect((await streamGET()).status).toBe(410);
    expect(analyzeRoute).not.toHaveProperty("GET");
    expect(childProcess.spawn).not.toHaveBeenCalled();
  });
});
