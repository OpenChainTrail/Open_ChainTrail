/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react-swc";

declare const process: { env: Record<string, string | undefined> };

// The ChainTrail service for development: start it with `chaintrail serve --port 7979`, as
// CONTRIBUTING says (its own default port is 7878), or point CHAINTRAIL_API at another address.
const API_TARGET = process.env.CHAINTRAIL_API ?? "http://127.0.0.1:7979";

export default defineConfig({
  plugins: [react()],
  // Relative paths so the same build works from `chaintrail serve --ui dist` and Tauri.
  base: "./",
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      // Traces can take a minute on first run (uncached data).
      "/api": { target: API_TARGET, changeOrigin: false, timeout: 300_000, proxyTimeout: 300_000 },
    },
  },
  test: {
    // Tests read styles.css as text (`?raw`): without this vitest hands them an empty string,
    // and the checks on it pass on nothing (found 2026-12-13).
    css: { include: [/styles\.css/] },
    // `npm run coverage` (weekly in CI, ADR-0094): a report to read, never a gate, so no
    // threshold is set.
    coverage: {
      provider: "v8",
      include: ["src/**/*.{ts,tsx}"],
      exclude: ["src/**/*.test.{ts,tsx}"],
      reporter: ["text-summary", "html", "lcov", "json-summary"],
      reportsDirectory: "coverage",
    },
  },
  build: {
    target: "es2022",
    // The PDF report's chunk (pdf-lib, its font kit and the fonts, about 1.3 MB) loads only
    // when a report is made; the app's own code stays under 1.2 MB.
    chunkSizeWarningLimit: 1400,
  },
});
