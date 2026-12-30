import path from "path";
import { expect, test, type Page } from "@playwright/test";

const CONTRACT = path.join(process.cwd(), "../contracts/fixtures/auth_gap_contract.rs");

/** Collects console errors (CSP violations included), page errors and API calls. */
function watch(page: Page) {
  const errors: string[] = [];
  const apiCalls: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("request", (request) => {
    if (new URL(request.url()).pathname.startsWith("/api/")) apiCalls.push(request.url());
  });
  return { errors, apiCalls };
}

test("/scan analyses a contract in the browser", async ({ page }) => {
  const seen = watch(page);
  await page.goto("/scan", { waitUntil: "networkidle" });
  await page.locator('input[type="file"]').setInputFiles(CONTRACT);
  await page.getByRole("button", { name: "Run Security Audit" }).click();

  await expect(page.getByText("Analysis Summary")).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText("S001").first()).toBeVisible();
  expect(seen).toEqual({ errors: [], apiCalls: [] });
});

test("/playground runs the sample contract", async ({ page }) => {
  const seen = watch(page);
  await page.goto("/playground", { waitUntil: "networkidle" });
  await page.getByRole("button", { name: "Run Script" }).click();

  await expect(page.getByRole("button", { name: /Findings \([1-9]\d*\)/ })).toBeVisible({
    timeout: 30_000,
  });
  expect(seen).toEqual({ errors: [], apiCalls: [] });
});

test("/dashboard analyses an uploaded contract", async ({ page }) => {
  const seen = watch(page);
  await page.goto("/dashboard", { waitUntil: "networkidle" });
  await page.getByTestId("contract-upload-input").setInputFiles(CONTRACT);

  await expect(page.getByText("S001").first()).toBeVisible({ timeout: 30_000 });
  expect(seen.errors).toEqual([]);
  expect(seen.apiCalls.filter((url) => url.includes("/api/analyze"))).toEqual([]);
});

test("/terminal analyses its sample contract", async ({ page }) => {
  const seen = watch(page);
  await page.goto("/terminal", { waitUntil: "networkidle" });
  await page.getByRole("button", { name: "Start New Analysis" }).click();

  await expect(page.getByText(/S0\d\d/).first()).toBeVisible({ timeout: 30_000 });
  expect(seen).toEqual({ errors: [], apiCalls: [] });
});

test("server routes are closed on an unconfigured deployment", async ({ request }) => {
  const source = { data: { source: "use soroban_sdk;" } };
  const key = { headers: { "x-api-key": "anything" } };

  expect((await request.get("/api/analyze?path=/etc")).status()).toBe(405);
  expect((await request.post("/api/analyze", source)).status()).toBe(503);
  expect((await request.get("/api/analyze/stream?path=/etc")).status()).toBe(410);
  expect((await request.post("/api/v1/analyze", { ...source, ...key })).status()).toBe(503);
  expect((await request.get("/api/recent-findings", key)).status()).toBe(401);
  expect(
    (await request.post("/api/recent-findings", { data: { findings: [] }, ...key })).status(),
  ).toBe(401);
  expect((await request.get("/metrics")).status()).toBe(401);
});

test("/stats renders usage numbers without client-side API calls", async ({ page }) => {
  const seen = watch(page);
  await page.goto("/stats", { waitUntil: "networkidle" });
  await expect(page.getByRole("heading", { name: "Usage", level: 1 })).toBeVisible();
  await expect(page.getByText(/real usage is higher/).first()).toBeVisible();
  await expect(page.getByRole("heading", { name: "Projects using Sanctifier" })).toBeVisible();
  expect(seen).toEqual({ errors: [], apiCalls: [] });
});
test("home page runs the real engine in the hero", async ({ page }) => {
  const seen = watch(page);
  await page.goto("/", { waitUntil: "networkidle" });
  await expect(page.getByRole("heading", { level: 1 })).toContainText("mainnet does.");
  const findings = page.getByRole("list", { name: "Findings" });
  await expect(findings.getByText("S001")).toBeVisible({ timeout: 20_000 });
  await expect(page.getByText(/Real engine, ran in your browser in \d+ ms/)).toBeVisible({ timeout: 20_000 });
  expect(seen).toEqual({ errors: [], apiCalls: [] });
});

test("home page shows its final state with reduced motion", async ({ browser }) => {
  const context = await browser.newContext({ reducedMotion: "reduce" });
  const page = await context.newPage();
  await page.goto("/", { waitUntil: "networkidle" });
  await expect(page.getByText("Scan your contract before your users do.")).toBeVisible();
  await expect(page.getByRole("list", { name: "Findings" }).getByText("S001")).toBeVisible({ timeout: 20_000 });
  await context.close();
});
