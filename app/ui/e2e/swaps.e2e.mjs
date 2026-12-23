#!/usr/bin/env node
// Browser checks of a payment into THORChain (ADR-0104), in mock mode (no network), on the demo
// trace the service's own test writes (fixtures/synthetic-btc_trace_swap.json: a real payment into
// the network's vault, a made-up payment before it): the Story says under its answer what the
// network's record states and that the other chain shows the payment out; "Continue on Ethereum"
// is a trace at that payment with the traced part as its share; the trace on the other chain
// starts by itself as a trace followed on the board, can be stopped, and is said in one line as a
// trace of its own. Then the same for USDC moved by Circle's CCTP (ADR-0116), on two recorded
// traces. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4199); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
// The made-up payment the demo trace starts at, and the real payment out on Ethereum.
const SEED = "66383fee723268ac0dedb769ffc66c6445aad9d2820d0a4b46f15c123941e6df";
const OUT = "0x220e5041b3dc804d30e004490cc835147da761deec197a4467565b5ec0963ba7";
const PAID = "0x445eED1Ac16c0669c182fF2174E37cea7A069e65";
// A real USDC payment to an app's contract on Ethereum, a part of which it burned by CCTP.
const CCTP_PAID = "0xe35477890b4f6d3e56d30e6607e102e75772a7b5266b0a030f116600869fe8cc";
const CCTP_APP = "0xec064a2084d84155da6690ce374ffe0099278618";
const USDC = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";

async function waitForServer() {
  for (let i = 0; i < 100; i++) {
    // A server left on the port (another run's) would answer for this one: stop instead.
    if (server.exitCode !== null) throw new Error(`vite preview could not start on port ${PORT} (is it taken?)`);
    try {
      if ((await fetch(BASE)).ok) return;
    } catch {
      // not up yet
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("vite preview did not start");
}

// Node runs vite itself (not through npx and a shell), so killing it stops the server and frees the port.
const server = spawn(process.execPath, ["node_modules/vite/bin/vite.js", "preview", "--port", String(PORT), "--strictPort", "--host", "127.0.0.1"], {
  cwd: root,
  stdio: "ignore",
});
const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};
const shot = async (page, name) => {
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, name) });
};
try {
  await waitForServer();
  const browser = await launchBrowser();
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2, colorScheme: "light" });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const text = async (sel) => ((await page.locator(sel).first().textContent()) ?? "").replace(/\s+/g, " ");

  // ---- The Story: the swap said beside the answer -------------------------------------------------
  await page.goto(`${BASE}/?mock=1&debug=1&delay=1500&carry=1#/trace?txid=${SEED}&vout=0&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  const note = await text(".swap-note");
  check(/Swapped through THORChain/.test(note), "the Story has a note on the swap under its answer");
  check(
    /1\.92 BTC went into THORChain, a network that swaps coins across chains\. Its record says it paid out 58\.94 ETH on Ethereum to 0x445eED…069e65, and Ethereum shows that payment\./.test(note),
    "it says what the network's record states and that the other chain shows the payment",
  );
  check(/Where it ended: THORChain \(bridge\)/.test(await text(".story-layer")), "the trace's own end is still THORChain, by its label");
  const next = page.locator(".swap-note a.btn", { hasText: "Continue on Ethereum" });
  const link = (await next.getAttribute("href")) ?? "";
  check(link.includes("chain=ethereum") && link.includes(`hash=${OUT}`) && link.includes(`to=${PAID}`) && /share=\d+/.test(link), "“Continue on Ethereum” is a trace at the paying transaction and its recipient, with the traced part as its share");
  await shot(page, "swap-story-running.png");

  // ---- It carries on by itself, shown and stoppable ------------------------------------------------
  const carry = page.locator(".carry-on");
  await carry.waitFor({ timeout: 10000 });
  const running = await text(".carry-on");
  check(/Carrying on on Ethereum: the swap network's record names the payment out, and that chain shows it/.test(running), "the trace on Ethereum starts by itself and says how the link is known");
  check((await carry.getByRole("button", { name: "Stop" }).count()) === 1, "it can be stopped from the Story");
  await page.locator(".carry-on .basis", { hasText: "Carried on" }).waitFor({ timeout: 30000 });
  const done = await text(".carry-on");
  check(/of this went on to Ethereum through a swap \(the network's own record, not a ledger fact\)\. Traced on there, as a trace of its own:/.test(done), "when it finishes the Story says the other trace's answer as that trace's");
  check(/Its record says it paid out 58\.94 ETH/.test(await text(".swap-note")), "the swap note stays as it was");
  await page.locator(".swap-note details.fold > summary").click();
  const fold = await text(".swap-note details.fold");
  check(/the network's statement, not a fact of the ledger this trace reads/.test(fold) && /not the same coins/.test(fold), "the fold says the record is the network's statement and the payout is not the same coins");
  await shot(page, "swap-story-carried.png");

  // ---- USDC through Circle's CCTP (ADR-0116): an app's contract passed a part of it on ---------------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1&delay=1500&carry=1#/trace?chain=ethereum&hash=${CCTP_PAID}&to=${CCTP_APP}&token=${USDC}&dir=forward&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  await page.locator(".carry-on").waitFor({ timeout: 10000 });
  check(/Carrying on on Arbitrum One: the bridge delivered it there/.test(await text(".carry-on")), "USDC burned by CCTP is carried on by itself on the chain where it was minted");
  await page.locator(".carry-on .basis", { hasText: "Carried on" }).waitFor({ timeout: 30000 });
  check(/27(\.\d+)?% of this went on to Arbitrum One through a bridge\. Traced on there, as a trace of its own:/.test(await text(".carry-on")), "the Story says which part went on, and the other trace's answer as that trace's");
  await shot(page, "cctp-story-carried.png");
  await page.getByRole("tab", { name: "Graph" }).click();
  await page.waitForTimeout(1500);
  await shot(page, "cctp-graph.png");

  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.slice(0, 3).join(" | ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
}
if (failures.length) {
  console.log(`\n${failures.length} swap check(s) failed`);
  process.exit(1);
}
console.log("\nall swap checks passed");
