#!/usr/bin/env node
// Browser checks of the names ChainTrail reads out of a contract's code (ADR-0127) and out of the
// keys a Bitcoin address shows (ADR-0132) or that run an address on another chain (ADR-0133), in mock mode
// (no network), on the demo trace the service's own test writes
// (fixtures/synthetic-eth_trace_deposit_code.json: made-up payments into a contract that has a
// listed code): the Story names the service as inferred, says what ties the contract to it and
// what to do, and never as a fact; the contract's own page says the same with its level, what
// was counted and the rule. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4201); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const PAID = "0x1d6e90b34fa7c258e0b9437d6a1cf825940be37d5f8a62c1047e9bd35a8f60c2";
const WALLET = "0x93ae47d10c6b28f5e0d7431a5fb8c2960e14d7a3";
const CONTRACT = "0x2e70b9c4583fd16a7b0498ecf2d35a61c80fe41d";
const KEY_PAID = "5d0c7ea91f42b83607ce1d95ab30f8674e2b9cd3510f7a68e4b2c91d076fa385";
const KEY_ADDRESS = "bc1qgft2l634zgkdvre20yxhyr8mm5emzzjm8jfmh3h48quadr82tpas4kx5kw";
const SAME_KEY_PAID = "4f0c9ad2e7b1683d5ca47e20f9381bb6d57e0a9c24f8163be0d97a5c18e362f4";
const SAME_KEY_WALLET = "TPB2MpMMsN5n3qsXBKDC9duMfaCdMqQeSg";
const SAME_KEY_ADDRESS = "TMCEEC2ozPtHbzbJ53LaPMcuQQw8YAszo4";
const SAME_KEY_TWIN = "0x7b1fd09c36ea2584c0d35fa1962eb74d80c3e95f";
const LENT_PAID = "5c08b1f7e92da346701bce58d3f94a6207e1bd85c6ea3f1940572bd86cf0a913";
const LENT_TO = "TFmSAxJXpHdHrB1GD3BGEefyctzSJ7LxJ1";
const LENDER = "TVA7UmNNMK3tSHtvTxHZbWxnH2sx53EmRD";
const TRON_USDT = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
const USDT = "0xdac17f958d2ee523a2206206994597c13d831ec7";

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
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, name), fullPage: false });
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

  /** What the end's own panel says it means: the Story says the name and that it is inferred, this says by what. */
  const means = async () => {
    await page.getByRole("tab", { name: "Graph", exact: true }).click();
    await page.waitForFunction(() => window.__chaintrailCy?.nodes(".lead").length > 0, null, { timeout: 15000 });
    // `void`: what `emit` gives back is the whole graph, and sending it took gigabytes.
    await page.evaluate(() => void window.__chaintrailCy.nodes(".lead")[0].emit("tap"));
    await page.locator("aside.side .details").waitFor({ timeout: 10000 });
    return await text("aside.side .details");
  };

  // ---- The Story of a payment into such a contract --------------------------------------------------
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?chain=ethereum&hash=${PAID}&to=${WALLET}&token=${USDT}&dir=forward&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  const headline = await text(".story-headline");
  check(/likely reached Example Exchange, an exchange\./.test(headline) && (await page.locator(".story-figure .basis.inference").count()) === 1, "the Story's answer names the exchange, as likely and inferred");
  const story = await text(".story-layer");
  check(!/how it moved the (funds|money)/.test(story), "it is never said to be known by how it moved the money");
  await shot(page, "code-story.png");
  check(/Inferred by the contract's code .*medium confidence/.test(await means()), "the end's panel says the contract's code ties it to the exchange, with the level");

  // ---- The contract's own page --------------------------------------------------------------------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/ethereum/address/${CONTRACT}`);
  const note = page.locator("section.deposit-code");
  await note.waitFor({ timeout: 15000 });
  const said = await text("section.deposit-code");
  check(/Likely a customer's deposit address at Example Exchange/.test(said), "the contract's page says whose customer's deposit address it likely is");
  check(/Medium/.test(said) && (await note.locator(".basis.inference").count()) === 1, "it is marked as inferred, with its level");
  await note.locator("details.fold > summary").first().click();
  const more = await text("section.deposit-code details.fold");
  check(/52,400 contracts on Ethereum had exactly this code/.test(more) && /465 of them were seen paying out/.test(more), "the fold says what was counted");
  check(/Anyone can make a contract with the same code, so this is a lead, not proof/.test(more), "and what the code does not show");
  await shot(page, "code-address.png");

  // ---- An account without a name, worked out from its own payments (ADR-0190) ------------------------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/ethereum/address/0x7be1c40d92a65f3e18d07b4c2f9a6e5d3081bc74`);
  const whose = page.getByRole("group", { name: "Likely a customer's deposit address at Example Exchange" });
  await whose.waitFor({ timeout: 15000 });
  check((await whose.locator(".basis.inference").count()) === 1 && /Medium/.test(await whose.innerText()), "an account without a name: whose it likely is, as inferred, with its level");
  check((await page.getByText("No labels for this address").count()) === 0, "and does not say beside it that it is unknown");
  await shot(page, "whose-address.png");
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/ethereum/address/0x3c52e8a90b7f146d08e9a1b5f7c2d640938eab1f`);
  const own = page.getByRole("group", { name: "Likely a wallet of Example Exchange" });
  await own.waitFor({ timeout: 15000 });
  check((await own.locator(".basis.inference").count()) === 1, "a company's own wallet without a name: which company's it likely is, as inferred (ADR-0197)");

  // ---- A Bitcoin address that holds an exchange's key (ADR-0132) ------------------------------------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?chain=bitcoin&txid=${KEY_PAID}&vout=0&dir=forward&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  check(/likely reached Example Exchange, an exchange\./.test(await text(".story-headline")) && (await page.locator(".story-figure .basis.inference").count()) === 1, "a Bitcoin trace names the exchange whose key the address holds, as likely and inferred");
  await shot(page, "key-story.png");
  check(/Inferred by .*key.*medium confidence/.test(await means()), "the end's panel says a key in its script ties it to the exchange");
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/address/${KEY_ADDRESS}`);
  const key = page.locator("section.key-name");
  await key.waitFor({ timeout: 15000 });
  const keySaid = await text("section.key-name");
  check(/Likely an address of Example Exchange/.test(keySaid) && /Medium/.test(keySaid) && (await key.locator(".basis.inference").count()) === 1, "the address's page says whose it likely is, as inferred, with its level");
  check((await page.getByText("No labels for this address").count()) === 0, "and does not say beside it that no label is known");
  await key.locator("details.fold > summary").first().click();
  check(/the same in all of 4,210 addresses seen with it/.test(await text("section.key-name details.fold")) && /a lead, not proof/.test(await text("section.key-name details.fold")), "the fold says what the name rests on, and that it is a lead");
  check(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), "nothing runs off the page's side");
  await shot(page, "key-address.png");

  // ---- A Tron address whose key runs a labelled address on Ethereum (ADR-0133) -----------------------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?chain=tron&hash=${SAME_KEY_PAID}&to=${SAME_KEY_WALLET}&token=${TRON_USDT}&dir=forward&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  check(/likely reached Example Exchange, an exchange\./.test(await text(".story-headline")) && (await page.locator(".story-figure .basis.inference").count()) === 1, "a Tron trace names the exchange whose key runs the address, as likely and inferred");
  await shot(page, "same-key-story.png");
  check(/Inferred by .*key.*high confidence/.test(await means()), "the end's panel says the private key ties it to the exchange");
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/tron/address/${SAME_KEY_ADDRESS}`);
  await page.locator("section.key-name").waitFor({ timeout: 15000 });
  check(/Likely an address of Example Exchange.*also runs an address labelled Example Exchange/.test(await text("section.key-name")), "the address's page says whose it likely is, and by which key");
  const others = page.locator("details.fold", { hasText: "The same key's address on Ethereum" });
  await others.locator("summary").click();
  check((await others.locator("a").first().getAttribute("href"))?.includes(SAME_KEY_TWIN), "and links the same key's address on Ethereum");
  await shot(page, "same-key-address.png");

  // ---- Money that still lies at an address one company's wallet lent energy to (ADR-0150) --------------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?chain=tron&hash=${LENT_PAID}&to=${LENT_TO}&token=${TRON_USDT}&dir=forward&run=1`);
  const lent = page.locator("li.fee-payer");
  await lent.waitFor({ timeout: 30000 });
  const lentSaid = await text("li.fee-payer");
  check(/Possibly a deposit address of Example Exchange/.test(lentSaid) && /Medium/.test(lentSaid) && (await lent.locator(".basis.inference").count()) === 1, "an address lent energy by one company's wallet is possibly that company's, inferred, with its level");
  check(/It has not been moved on yet. Ask Example Exchange soon./.test(lentSaid), "it says the money is still there and to ask soon");
  check(!/Example Exchange/.test(await text(".story-headline")), "the answer itself names no company");
  await shot(page, "lent-story.png");
  await lent.locator("details > summary").first().click();
  const lentMore = await text("li.fee-payer details");
  check(lentMore.includes(LENDER) && /does not say which customer/.test(lentMore), "the fold gives the lender and says the customer is not known");
  check(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), "nothing runs off the page's side");
  await shot(page, "lent-fold.png");

  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.slice(0, 3).join(" | ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
}
if (failures.length) {
  console.log(`\n${failures.length} name check(s) failed`);
  process.exit(1);
}
