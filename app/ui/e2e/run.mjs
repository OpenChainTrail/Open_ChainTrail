// Runs the browser checks one after another (`npm run e2e`), each to its end whatever the one before
// did, and says at the end which failed. Names pick scripts: `npm run e2e -- story graph`.
// CT_E2E_JOBS=<n> runs n at once (each has its own port): for a quick look, not for a check of timing.

import { spawn } from "node:child_process";
import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const all = readdirSync(join(root, "e2e")).flatMap((f) => (f.endsWith(".e2e.mjs") ? [f.slice(0, -".e2e.mjs".length)] : [])).sort();
const asked = process.argv.slice(2);
const unknown = asked.filter((name) => !all.includes(name));
if (unknown.length > 0) {
  console.error(`No such browser check: ${unknown.join(", ")}. There are: ${all.join(", ")}.`);
  process.exit(2);
}

const jobs = Number(process.env.CT_E2E_JOBS ?? 1);
if (!Number.isInteger(jobs) || jobs < 1) throw new Error("CT_E2E_JOBS must be a whole number, 1 or more");

/** One script to its end: true when it passed. With several at once its lines are printed together. */
const run = (name) =>
  new Promise((done) => {
    const alone = jobs === 1;
    if (alone) console.log(`\n== ${name}`);
    const child = spawn(process.execPath, [`e2e/${name}.e2e.mjs`], { cwd: root, stdio: alone ? "inherit" : ["ignore", "pipe", "pipe"] });
    let said = "";
    child.stdout?.on("data", (d) => (said += d));
    child.stderr?.on("data", (d) => (said += d));
    child.on("close", (code) => {
      if (!alone) console.log(`\n== ${name}\n${said}`);
      done(code === 0);
    });
  });

const waiting = asked.length > 0 ? [...asked] : [...all];
const failed = [];
await Promise.all(
  Array.from({ length: jobs }, async () => {
    for (let name = waiting.shift(); name !== undefined; name = waiting.shift()) if (!(await run(name))) failed.push(name);
  }),
);
console.log(failed.length === 0 ? "\nEvery browser check passed." : `\nFailed: ${failed.join(", ")}. Again, alone: npm run e2e -- ${failed.join(" ")}`);
process.exit(failed.length === 0 ? 0 : 1);
