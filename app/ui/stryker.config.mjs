// StrykerJS: plants small bugs, one at a time, in the UI's amount, model, route-table and
// report code, and runs the vitest tests that cover each one (ADR-0094). Run weekly and from
// the Actions tab by .github/workflows/mutants.yml, one file per job; locally:
//   npx stryker run --mutate src/lib/format.ts
// A survivor is something to read, never a failed check: no score breaks the run.
/** @type {import("@stryker-mutator/api/core").PartialStrykerOptions} */
export default {
  testRunner: "vitest",
  plugins: ["@stryker-mutator/vitest-runner"],
  vitest: { configFile: "vite.config.ts" },
  mutate: ["src/lib/format.ts", "src/lib/model.ts", "src/lib/routeTable.ts", "src/lib/report.ts"],
  coverageAnalysis: "perTest",
  reporters: ["clear-text", "progress", "html", "json"],
  htmlReporter: { fileName: "reports/mutation/mutation.html" },
  jsonReporter: { fileName: "reports/mutation/mutation.json" },
  thresholds: { high: 80, low: 60, break: null },
  tempDirName: ".stryker-tmp",
  cleanTempDir: "always",
  concurrency: 4,
  timeoutMS: 60000,
};
