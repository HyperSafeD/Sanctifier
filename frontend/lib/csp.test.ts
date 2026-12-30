import { describe, expect, it } from "vitest";
import { buildCsp } from "./csp";

const directive = (csp: string, name: string) =>
  csp.split("; ").find((d) => d.startsWith(`${name} `));

describe("buildCsp", () => {
  it("allows only nonced scripts and WebAssembly on production pages", () => {
    const csp = buildCsp({ nonce: "abc" });
    expect(directive(csp, "script-src")).toBe(
      "script-src 'self' 'wasm-unsafe-eval' 'nonce-abc' 'strict-dynamic'",
    );
    expect(directive(csp, "style-src")).toBe("style-src 'self' 'nonce-abc'");
  });

  it("never allows inline scripts or eval in production", () => {
    for (const csp of [buildCsp(), buildCsp({ nonce: "abc" })]) {
      expect(directive(csp, "script-src")).not.toContain("'unsafe-inline'");
      expect(directive(csp, "script-src")).not.toContain("'unsafe-eval'");
    }
  });
});
