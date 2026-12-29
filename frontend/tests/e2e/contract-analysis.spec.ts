import path from "path";
import { expect, test } from "@playwright/test";

test("uploads a contract to the dashboard and shows what the engine found", async ({ page }) => {
  const apiCalls: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/api/analyze")) apiCalls.push(request.url());
  });

  await page.goto("/dashboard", { waitUntil: "networkidle" });
  await page
    .getByTestId("contract-upload-input")
    .setInputFiles(path.join(process.cwd(), "tests/e2e/fixtures/vulnerable-contract.rs"));

  // The fixture calls panic! inside `transfer`.
  await expect(page.getByText("S002").first()).toBeVisible({ timeout: 30_000 });
  expect(apiCalls).toEqual([]);
});
