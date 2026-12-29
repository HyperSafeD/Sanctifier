import { defineConfig, devices } from "@playwright/test";

const PORT = 3100;

/** Runs against `next build` output, where the real Content-Security-Policy applies. */
export default defineConfig({
  testDir: "./tests/e2e-production",
  fullyParallel: true,
  reporter: "list",
  use: { baseURL: `http://127.0.0.1:${PORT}` },
  webServer: {
    command: `npm run start -- --hostname 127.0.0.1 --port ${PORT}`,
    url: `http://127.0.0.1:${PORT}/scan`,
    reuseExistingServer: false,
    timeout: 60_000,
    // Must hold with nothing configured, as on a fresh deployment.
    env: { SANCTIFIER_BIN: "", API_KEYS: "", METRICS_TOKEN: "" },
  },
  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"], channel: process.env.PLAYWRIGHT_CHANNEL },
    },
  ],
});
