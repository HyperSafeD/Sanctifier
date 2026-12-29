import { test, expect, Page } from "@playwright/test";

/**
 * CSP header as served by `next dev`, which needs a looser policy than
 * production. tests/e2e-production covers the policy visitors actually get.
 */

test.describe("WASM CSP Security", () => {
  test("/playground gets a nonce-based script-src without inline allowances", async ({ page }: { page: Page }) => {
    // No route interception: assert the header Next.js actually sends for this route.
    const response = await page.goto("/playground");
    expect(response).not.toBeNull();

    const headers = response!.headers();
    const csp = headers["content-security-policy"] ?? headers["content-security-policy-report-only"];
    expect(csp).toBeDefined();

    const scriptSrc = csp!
      .split(";")
      .map((directive) => directive.trim())
      .find((directive) => directive.startsWith("script-src"));
    expect(scriptSrc).toMatch(/'nonce-[A-Za-z0-9+/=]+'/);
    expect(scriptSrc).toContain("'wasm-unsafe-eval'");
    expect(scriptSrc).not.toContain("'unsafe-inline'");
  });
});
