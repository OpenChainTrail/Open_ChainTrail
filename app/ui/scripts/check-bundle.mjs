// The size of what a page loads, checked after every build (`npm run build`): the app's own
// code, which every start reads, and each part that loads only when it is used. Limits a little
// above today's sizes: a new dependency or a file pulled into the first load fails here, and
// raising a limit is then a decision someone makes.

import { readdirSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";

const DIR = fileURLToPath(new URL("../dist/assets/", import.meta.url));
/** Kilobytes (1,000 bytes) by the start of a file's name; recorded example traces are data. */
const LIMITS = { "index-": 1350, "GraphCanvas-": 550, "Scene3D-": 650, "pdfExport-": 1400 };
const OTHER = 250;
const DATA = /_(trace|address|tx)|^(mock|synthetic|addresses|cases|labels|verify)/;

let bad = 0;
for (const name of readdirSync(DIR).filter((f) => f.endsWith(".js"))) {
  if (DATA.test(name)) continue;
  const key = Object.keys(LIMITS).find((k) => name.startsWith(k));
  const limit = key ? LIMITS[key] : OTHER;
  const kb = statSync(DIR + name).size / 1000;
  if (key) console.log(`${kb.toFixed(0).padStart(5)} kB of ${limit}  ${name}`);
  if (kb > limit) {
    bad += 1;
    console.error(`${name} is ${kb.toFixed(0)} kB, over its limit of ${limit} kB (scripts/check-bundle.mjs)`);
  }
}
if (bad > 0) process.exit(1);
