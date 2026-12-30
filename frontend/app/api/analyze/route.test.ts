import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { POST } from "./route";
import { NextRequest } from "next/server";
import * as fs from "fs/promises";
import * as childProcess from "child_process";

// Mock modules
vi.mock("fs/promises");
vi.mock("child_process");
vi.mock("../../lib/transform", () => ({
  normalizeReport: vi.fn((report) => report),
  transformReport: vi.fn((report) => []),
}));
vi.mock("../../lib/audit-trail", () => ({
  recordScanAudit: vi.fn(),
}));

describe("/api/analyze POST - temp dir cleanup", () => {
  let mockTempDir: string;

  beforeEach(() => {
    mockTempDir = "/tmp/sanctifier-contract-test123";
    vi.clearAllMocks();
    vi.stubEnv("SANCTIFIER_BIN", "/usr/local/bin/sanctifier");

    // Mock mkdtemp to return a test directory
    vi.mocked(fs.mkdtemp).mockResolvedValue(mockTempDir);
    vi.mocked(fs.writeFile).mockResolvedValue(undefined);
    vi.mocked(fs.rm).mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.unstubAllEnvs();
    vi.restoreAllMocks();
  });

  it("never spawns a process unless SANCTIFIER_BIN is configured", async () => {
    vi.stubEnv("SANCTIFIER_BIN", "");
    const res = await POST(
      new NextRequest("http://localhost:3000/api/analyze", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ source: "use soroban_sdk;" }),
      }),
    );
    expect(res.status).toBe(503);
    expect(childProcess.spawn).not.toHaveBeenCalled();
  });

  it("ignores a caller-supplied binary path", async () => {
    vi.mocked(childProcess.spawn).mockImplementation(() => {
      throw new Error("stop here");
    });
    await POST(
      new NextRequest("http://localhost:3000/api/analyze", {
        method: "POST",
        headers: { "content-type": "application/json", "x-sanctifier-bin-path": "/bin/sh" },
        body: JSON.stringify({ source: "use soroban_sdk;" }),
      }),
    );
    expect(childProcess.spawn).toHaveBeenCalledOnce();
    expect(vi.mocked(childProcess.spawn).mock.calls[0][0]).not.toBe("/bin/sh");
  });

  it("should clean up temp dir on successful analysis", async () => {
    // Mock successful CLI execution
    const mockSpawn = vi.fn().mockReturnValue({
      stdout: { on: vi.fn((event, cb) => event === "data" && cb('{"findings":[]}')) },
      stderr: { on: vi.fn() },
      on: vi.fn((event, cb) => event === "close" && cb(0)),
    });
    vi.mocked(childProcess.spawn).mockImplementation(mockSpawn as any);

    const request = new NextRequest("http://localhost:3000/api/analyze", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ source: "use soroban_sdk;\nfn test() {}" }),
    });

    await POST(request);

    expect(fs.rm).toHaveBeenCalledWith(mockTempDir, { recursive: true, force: true });
  });

  it("should clean up temp dir when CLI times out", async () => {
    // Mock CLI that never completes (simulates timeout)
    const mockSpawn = vi.fn().mockReturnValue({
      stdout: { on: vi.fn() },
      stderr: { on: vi.fn() },
      on: vi.fn(), // Never calls close callback
      kill: vi.fn(),
    });
    vi.mocked(childProcess.spawn).mockImplementation(mockSpawn as any);

    // Mock timeout by making the promise reject
    vi.spyOn(global, "setTimeout").mockImplementation(((cb: () => void) => {
      cb(); // Immediately trigger timeout
      return 1 as any;
    }) as any);

    const request = new NextRequest("http://localhost:3000/api/analyze", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ source: "use soroban_sdk;\nfn test() {}" }),
    });

    await POST(request);

    // Verify temp dir was cleaned up despite timeout
    expect(fs.rm).toHaveBeenCalledWith(mockTempDir, { recursive: true, force: true });
  });

  it("should clean up temp dir when CLI throws error", async () => {
    // Mock CLI that errors
    const mockSpawn = vi.fn().mockReturnValue({
      stdout: { on: vi.fn() },
      stderr: { on: vi.fn() },
      on: vi.fn((event, cb) => {
        if (event === "error") {
          cb(new Error("CLI execution failed"));
        }
      }),
    });
    vi.mocked(childProcess.spawn).mockImplementation(mockSpawn as any);

    const request = new NextRequest("http://localhost:3000/api/analyze", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ source: "use soroban_sdk;\nfn test() {}" }),
    });

    await POST(request);

    // Verify temp dir was cleaned up despite error
    expect(fs.rm).toHaveBeenCalledWith(mockTempDir, { recursive: true, force: true });
  });

  it("should clean up temp dir when file write fails", async () => {
    // Mock writeFile to fail
    vi.mocked(fs.writeFile).mockRejectedValue(new Error("Disk full"));

    const request = new NextRequest("http://localhost:3000/api/analyze", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ source: "use soroban_sdk;\nfn test() {}" }),
    });

    await POST(request);

    // Verify temp dir was cleaned up despite write failure
    expect(fs.rm).toHaveBeenCalledWith(mockTempDir, { recursive: true, force: true });
  });

  it("should handle rm failure gracefully", async () => {
    // Mock rm to fail (e.g., permission denied)
    vi.mocked(fs.rm).mockRejectedValue(new Error("Permission denied"));

    const mockSpawn = vi.fn().mockReturnValue({
      stdout: { on: vi.fn((event, cb) => event === "data" && cb('{"findings":[]}')) },
      stderr: { on: vi.fn() },
      on: vi.fn((event, cb) => event === "close" && cb(0)),
    });
    vi.mocked(childProcess.spawn).mockImplementation(mockSpawn as any);

    const request = new NextRequest("http://localhost:3000/api/analyze", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ source: "use soroban_sdk;\nfn test() {}" }),
    });

    // Should not throw even if rm fails
    await expect(POST(request)).resolves.toBeDefined();
  });

  // Last, because it uses up the limit the tests above share.
  it("cannot be rate limited around by forging the client address", async () => {
    const post = (headers: Record<string, string>) =>
      POST(
        new NextRequest("http://localhost:3000/api/analyze", {
          method: "POST",
          headers: { "content-type": "application/json", ...headers },
          body: JSON.stringify({ source: "fn main() {}" }),
        }),
      );

    let last = 0;
    for (let i = 0; i < 15; i++) {
      const ip = `198.51.100.${i}`;
      last = (await post({ "x-forwarded-for": ip, "x-real-ip": ip, "x-vercel-forwarded-for": ip })).status;
    }
    expect(last).toBe(429);

    // The configured header separates clients; an entry the caller prepends does not.
    vi.stubEnv("TRUSTED_IP_HEADER", "x-real-ip");
    expect((await post({ "x-real-ip": "203.0.113.1" })).status).toBe(422);
    for (let i = 0; i < 15; i++) {
      last = (await post({ "x-real-ip": `198.51.100.${i}, 203.0.113.1` })).status;
    }
    expect(last).toBe(429);

    vi.stubEnv("VERCEL", "1");
    expect((await post({ "x-vercel-forwarded-for": "203.0.113.2" })).status).toBe(422);
  });
});
