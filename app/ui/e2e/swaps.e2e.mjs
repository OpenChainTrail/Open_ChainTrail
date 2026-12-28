#!/usr/bin/env node
// Browser checks of a payment into THORChain (ADR-0104), in mock mode (no network), on the demo
// trace the service's own test writes (fixtures/synthetic-btc_trace_swap.json: a real payment into
// the network's vault, a made-up payment before it): the Story says under its answer what the
// network's record states and that the other chain shows the payment out; "Continue on Ethereum"
// is a trace at that payment with the traced part as its share; the trace on the other chain
// starts by itself as a trace followed on the board, can be stopped, and is said in one line as a
// trace of its own. Then the same for USDC moved by Circle's CCTP (ADR-0117), on two recorded
// traces, and for two real payments into NEAR Intents (ADR-0125): USDT whose payment out on Tron is
// inferred, and a bitcoin that lies unspent although the service has paid out for it.
// Run after `npm run build`:  npm run e2e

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

// Real payments into NEAR Intents: 720.18 USDT on Ethereum, and a coin its bridge still holds.
const NEAR_PAID = "0xe82da1bd1b72ad1ff21ad61baa417db2606bf3e28b10059d149d2236adf24875";
const NEAR_ADDRESS = "0x8c7c9118dd197d97e4eb33f783e899330a7f1285";
const USDT = "0xdac17f958d2ee523a2206206994597c13d831ec7";
const NEAR_COIN = "f0ba067b81886d4c27976aa1ca4e95785b5f7a2886bf91c605bfebd32218c1e8";

// Made-up payments into and out of Bridgers (crates/ct-service/src/swaps/bridgers/tests.rs).
const BRIDGERS_IN = "b41d6e0b".repeat(8);
const BRIDGERS_OUT = "b41d6e15".repeat(8);
// A made-up payment into a busy vault no label names (crates/ct-service/src/tests/swap_vault.rs).
const VAULT_PAID = "7e0b52c94d1f86a3e95b07cd2814f6a07bd3915ce24f806a19c7d5e3b2084f61";
// A made-up payment into a wallet that pays many people in batches (crates/ct-service/src/tests/batches.rs).
const BATCHES_PAID = "ba7c40d1968e2f35b07ac94d1e6835f2904bd7c36a1f58e0927cb4d3e6a1805f";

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
  check((await page.locator(".story-outcomes > li").first().locator(".swap-note").count()) === 1 && /58\.94 ETH on Ethereum/.test(await text(".swap-note summary")), "the Story has a line on the swap under THORChain's own row");
  check(
    /1\.92 BTC went into THORChain, a network that swaps coins across chains\. Its record says it paid out 58\.94 ETH on Ethereum to 0x445eED…069e65, and Ethereum shows that payment\./.test(note),
    "it says what the network's record states and that the other chain shows the payment",
  );
  check(/THORChain bridge/.test(await text("button.story-outcome")) && /labelled THORChain/.test(await text(".story-headline")), "the trace's own end is still THORChain, by its label");
  const next = page.locator(".story-todo .main-action a", { hasText: "Continue on Ethereum" });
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
  await page.locator(".swap-note details > summary").click();
  const fold = await text(".swap-note details");
  check(/the network's statement, not a fact of the ledger this trace reads/.test(fold) && /not the same coins/.test(fold), "the fold says the record is the network's statement and the payout is not the same coins");
  await shot(page, "swap-story-carried.png");

  // ---- USDC through Circle's CCTP (ADR-0117): an app's contract passed a part of it on ---------------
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

  // ---- NEAR Intents (ADR-0125): what NEAR's public ledger says, and a payment there that fits ---------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1&delay=1500&carry=1#/trace?chain=ethereum&hash=${NEAR_PAID}&to=${NEAR_ADDRESS}&token=${USDT}&dir=forward&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  const near = await text(".swap-note");
  check(/NEAR Intents/.test(await text("button.story-outcome")) && /NEAR's public ledger/.test(await text(".swap-note summary")), "the note names the service, and NEAR's public ledger as what it rests on");
  check(
    /NEAR's public ledger says it paid out 719\.35 USDT on Tron to TPngVF5X…uEywt3, and Tron shows a payment that fits\./.test(near),
    "it says what the ledger states, and that the payment on Tron is one that fits, not that it is named",
  );
  await page.locator(".carry-on").waitFor({ timeout: 10000 });
  check(/Carrying on on Tron: NEAR's public ledger states the payment out, and that chain shows one that fits/.test(await text(".carry-on")), "the trace on Tron starts by itself");
  await page.locator(".carry-on .basis", { hasText: "Carried on" }).waitFor({ timeout: 30000 });
  check(/through a swap \(which payment there is this one's is inferred\)/.test(await text(".carry-on")), "the Story says that the link between the two traces is inferred");
  await page.locator(".swap-note details > summary").click();
  check(/That it is the payment the record means is an inference/.test(await text(".swap-note details")), "the fold says what is a fact there and what is inferred");
  await shot(page, "near-story-carried.png");

  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?txid=${NEAR_COIN}&vout=0&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  check(/All of the money went into NEAR Intents, a swap service that paid out on Tron by its own record\./.test(await text(".story-headline")), "an unspent coin the service has paid out for is not said as money still held there");
  const advice = await text(".next-steps");
  check(/freezing the coin here would not stop it/.test(advice) && !/a freeze may still be possible/.test(advice), "the advice does not promise that a freeze there would help");
  check((await page.locator(".story-todo .main-action a", { hasText: "Continue on Tron" }).count()) === 1, "and the payment out on Tron can be followed");
  await shot(page, "near-story-rest.png");

  // ---- Bridgers (ADR-0147): the Bitcoin payment's own note, forward and on the way back --------------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1&delay=1500&carry=1#/trace?txid=${BRIDGERS_IN}&vout=0&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  const bridgers = await text(".swap-note");
  check(
    /Bridgers: its note asks for USDT on Tron/.test(await text(".swap-note summary")) && /The payment's own note asks for USDT on Tron to TAcN9gFv…\w+, and Tron shows a payment that fits\./.test(bridgers),
    "a payment into Bridgers: the note's words, and that the payment on Tron is one that fits",
  );
  await page.locator(".carry-on .basis", { hasText: "Carried on" }).waitFor({ timeout: 30000 });
  check(/which payment there is this one's is inferred/.test(await text(".carry-on")), "it carries on on Tron by itself, the link said as inferred");
  await page.locator(".swap-note details > summary").click();
  await shot(page, "bridgers-story.png");

  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1&carry=1#/trace?txid=${BRIDGERS_OUT}&vout=0&dir=backward&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  check(/came out of Bridgers.*it was made for 3,050\.25 USDT on Tron, paid in by TAX4GjRB…/.test(await text(".swap-note")), "backward it says what was paid in for the payment, and by whom");
  const behind = (await page.locator(".story-todo .main-action a", { hasText: "Continue back on Tron" }).getAttribute("href")) ?? "";
  check(/dir=backward/.test(behind) && /chain=tron/.test(behind), "“Continue back on Tron” is a backward trace there");
  check((await page.locator(".carry-on").count()) === 0, "backward nothing starts by itself");
  await shot(page, "bridgers-story-back.png");

  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?txid=${VAULT_PAID}&vout=0&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  check(/likely reached THORChain, a bridge/.test(await text(".story-headline")) && (await page.locator(".story-figure .basis.inference").count()) === 1, "a busy address whose own payments show a vault is said as likely the network's");
  await shot(page, "swap-vault-story.png");

  // A wallet that pays many people in batches: what it does, never whose it is (ADR-0156).
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?txid=${BATCHES_PAID}&vout=0&run=1`);
  await page.waitForFunction(() => /pays many people/.test(document.querySelector(".story-headline")?.textContent ?? ""), null, { timeout: 30000 });
  const batches = await text("main");
  check(/pays many people in batches, owner unknown/.test(batches), "a wallet that pays many people in batches is said as that, its owner unknown");
  const through = page.locator(".story-actions a", { hasText: "Trace onward through this wallet" });
  const href = (await through.count()) > 0 ? await through.first().getAttribute("href") : "";
  check(/via=chain/.test(href ?? ""), `the trace can go on past it, marked as possibly other people's payments (${href})`);
  check(!/through this service|which service this is/.test(batches), "nothing there calls it a service");
  check(!/Suggest a name/.test(batches), "nobody is asked to suggest a public name for it");
  await shot(page, "batches-story.png");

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
