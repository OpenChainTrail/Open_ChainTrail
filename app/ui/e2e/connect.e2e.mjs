#!/usr/bin/env node
// Browser checks of "Are these wallets connected?" (ADR-0115), in mock mode (no network), on the
// made-up answer the service's own test writes (fixtures/synthetic-btc_connect.json).
// Run after `npm run build`:  npm run e2e -- connect

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4200); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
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
  // By its place: its words change to "Comparing…" while it runs.
  const compare = page.locator('.connect-form button[type="submit"]');

  await page.goto(`${BASE}/?mock=1&delay=1500#/`);
  await page.setViewportSize({ width: 1440, height: 900 });
  const first = await page.locator(".examples > *").first().boundingBox();
  check(first !== null && first.y + first.height <= 900, "the start page's first documented case is on the first screen at 1440 x 900");
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.getByRole("link", { name: "Several wallets? See if they are connected" }).click();
  await page.waitForFunction(() => document.querySelector(".connect-form textarea")?.value.includes("\n"));
  check((await page.locator(".connect-answer").count()) === 0, "nothing is compared before the button is pressed");
  await page.locator(".connect-form textarea").fill("121PfQFAbJWbGEpfCfMPrtVRwa776jvoWn");
  check((await compare.isDisabled()) && /Paste at least two/.test(await text(".connect-form")) && !/Press Compare/.test(await text(".connect-form")), "one address alone cannot be compared, and the page says what is missing");
  await page.locator(".connect-form textarea").fill("121PfQFAbJWbGEpfCfMPrtVRwa776jvoWn, 126hYM5ueRNjeiSdQGUXDEzNwG2PSfR98J");
  const reach = page.locator(".connect-form details");
  await reach.locator("summary").click();
  await page.locator('[data-field="wallets"]').fill("0");
  await compare.click();
  check(/from 1 to 5000/.test(await text(".form-error")) && (await page.locator(".progress").count()) === 0, "a limit that cannot be is refused beside its field");
  await page.locator('[data-field="wallets"]').fill("500");
  await page.locator('[data-field="steps"]').fill("6");
  check((await page.locator(".form-error").count()) === 0, "the message goes once the field is changed");
  check(/up to 500 extra wallets, 6 steps out/.test(await text(".connect-form summary")) && /about 9 minutes/.test(await text(".connect-form details")), "how far to look is the person's choice, with its time");
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, "connect-reach.png") });
  await compare.click();
  check(await compare.evaluate((b) => document.activeElement === b), "the button keeps the focus while it compares");
  check(/wallets=500&steps=6/.test(page.url()), "the link keeps how far it looked");
  await page.locator(".progress").waitFor();
  check(/to go/.test(await text(".progress")) || /Reading/.test(await text(".progress")), "it says how far it is");
  // Left while it runs: the strip lists it, and its link opens the answer.
  await page.getByRole("link", { name: "Labels", exact: true }).click();
  await page.locator('[data-task="compare"]').waitFor();
  check(true, "left while it runs, it is listed at the bottom of the window");
  await page.locator('[data-task="compare"][data-state="finished"]').waitFor({ timeout: 10000 });
  await page.locator('[data-task="compare"] a').first().click();
  await page.locator(".connect-answer").waitFor();
  check((await text(".connect-answer h2")) === "4 of the 5 wallets probably have one owner.", "the answer comes first, as probable");
  check(/not a fact/.test(await text(".connect-answer")) && /Medium/.test(await text(".connect-level")), "it says it is a conclusion, with its confidence");
  check(/How this can be wrong\. Two people who build one transaction together/.test(await text(".connect-answer .callout")), "the answer itself says how it can be wrong");
  if (process.env.CT_E2E_SHOTS) await page.locator(".connect-answer").screenshot({ path: join(process.env.CT_E2E_SHOTS, "connect-answer.png") });
  check(/9 wallets were emptied into one address/.test(await text(".connect-signs")) && !/More wallets, probably/.test(await text(".connect-answer, .connect-result")), "the wave is counted, its other wallets are not offered as the same owner's");
  check((await page.locator(".connect-map .cm-wallet").count()) === 7 && (await page.locator(".connect-map .cm-hub").count()) === 1, "the drawing has every wallet, the two between them and the address they were emptied into");
  check(/Inferred, medium confidence/.test(await text(".connect-result .sr-only, .connect .sr-only")), "a screen reader hears that the answer is inferred, with its confidence");
  check(/also read \d+ wallets you did not paste/.test(await text(".connect-further")), "it says how far it looked");
  await page.locator(".connect-further summary").first().click();
  check(/Wallet 5: 1 other wallet, probably of the same holder, who can be a service.*Medium.*How this can be wrong/.test(await text(".connect-further")) && (await page.locator(".connect-further .connect-others li").count()) === 1, "a wallet joined to none of them shows its own other wallet");
  check((await page.locator(".why").count()) === 0, "at Standard no rule is explained (ADR-0188)");
  await page.getByRole("switch", { name: "Advanced" }).click();
  await page.locator(".connect-signs .why summary").first().click();
  check(/in the glossary|owner|holder/.test(await text(".connect-signs .why")), "at Advanced “Why am I seeing this?” opens the rule");
  await page.getByRole("switch", { name: "Advanced" }).click();
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, "connect.png") });
  const again = page.locator(".connect-further").getByRole("button", { name: /compare again/ }).first();
  await again.click();
  await page.locator(".progress").waitFor();
  check(await compare.evaluate((b) => document.activeElement === b), "the focus is not lost while it compares again");
  await page.locator(".connect-answer").waitFor({ timeout: 10000 });
  await page.goBack();
  await page.locator(".connect-answer").waitFor({ timeout: 1000 });
  check(true, "Back shows the earlier answer at once");

  await page.locator(".connect-form textarea").fill("121PfQFAbJWbGEpfCfMPrtVRwa776jvoWn");
  check(/not about the addresses now in the box/.test(await text(".callout[role=status]")) && (await page.locator(".connect-result.stale").count()) === 1, "other addresses typed: the answer says it is about the earlier ones");

  // Ethereum: the chain is told by the addresses, and nobody is joined.
  const evm = ["0x00000000219ab540356cbb839cbe05303d7705fa", "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2"];
  await page.locator(".connect-form textarea").fill(`${evm[0]} 121PfQFAbJWbGEpfCfMPrtVRwa776jvoWn`);
  check((await compare.isDisabled()) && /different chains/.test(await text(".connect-form")), "addresses of two chains are not compared, and the page says why");
  await page.locator(".connect-form textarea").fill(evm.join("\n"));
  await page.locator('[data-field="chain"]').selectOption("base");
  check(/On Base OpenChainTrail has no tested sign that proves one owner/.test(await text(".connect-form")), "an 0x address is meant on the chain the person chooses");
  await page.locator('[data-field="chain"]').selectOption("ethereum");
  await compare.click();
  await page.getByRole("heading", { name: "Only weak links: nothing here shows one owner." }).waitFor({ timeout: 10000 });
  check(/no tested sign that proves one owner/.test(await text(".connect-answer")) && /chain=ethereum/.test(page.url()), "on Ethereum it lists dealings and joins nobody");
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, "connect-eth.png"), fullPage: true });
  // A link to another chain, opened in the same window: the choice is the link's, and Back sets it back.
  const meant = page.locator('[data-field="chain"]');
  const ofEthereum = page.url();
  await page.goto(ofEthereum.replace("chain=ethereum", "chain=base"));
  const onBase = await meant.inputValue();
  await page.goto(ofEthereum);
  check(onBase === "base" && (await meant.inputValue()) === "ethereum", `the chain chosen is the one the link names (${onBase})`);

  // Tron wallets are answered about Tron wallets, in the demo too.
  await page.locator(".connect-form textarea").fill("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t\nTXYZopYRdj2D9XRtbG411XZZ3kM5VkAeBf");
  await compare.click();
  await page.waitForFunction(() => /T9yD/.test(document.querySelector(".connect")?.textContent ?? ""), null, { timeout: 10000 }).catch(() => {});
  const about = await text(".connect-result");
  check(/T9yD14/.test(about) && !/0x[0-9a-f]/.test(about), "Tron wallets are answered about Tron wallets");
  check(/Wallet 1 has full control over wallet 3\./.test(about) && !/No link found/.test(about), "one Tron account's full control over another opens the answer");
  check((await page.locator(".connect-map title", { hasText: "Full control" }).count()) > 0, "the drawing shows full control");
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, "connect-tron.png"), fullPage: true });

  // A phone: only the drawing may be wider than the window, in its own box.
  await page.setViewportSize({ width: 390, height: 800 });
  const wide = await page.evaluate(() => document.querySelector(".page").scrollWidth - document.querySelector(".page").clientWidth);
  check(wide <= 0, "at 390 px nothing is wider than the window");
  check(errors.length === 0, `no errors in the console${errors.length ? `: ${errors.join("; ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.error(e);
} finally {
  server.kill();
}
if (failures.length) {
  console.error(`${failures.length} failed`);
  process.exit(1);
}
