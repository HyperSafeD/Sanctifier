import { defineConfig } from "vitest/config";
import path from "path";

export default defineConfig({
  test: {
    environment: "happy-dom",
    globals: true,
    setupFiles: ["./tests/setup.ts"],
    include: ["**/*.test.{ts,tsx}"],
    coverage: {
      provider: "v8",
      reportsDirectory: "./coverage",
      include: ["app/components/**/*.tsx", "app/lib/**/*.ts"],
      // Baseline measured 2026-12-23 (lines/statements 43.95%, functions 86.39%,
      // branches 85.2%). Line/statement thresholds are set just below that
      // baseline so CI is honest about current coverage; raise them as tests
      // are added for the currently-untested components/lib modules.
      thresholds: {
        lines: 40,
        functions: 60,
        branches: 50,
        statements: 40,
      },
    },
  },
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "."),
      "server-only": path.resolve(__dirname, "./tests/__mocks__/server-only.ts"),
    },
  },
});
