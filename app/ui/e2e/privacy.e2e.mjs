#!/usr/bin/env node
// Browser checks of the privacy controls in mock mode:
// each chain on the start page links to its part of "Who sees your lookups",
// which lists the hosts; a proxy of the wrong shape is refused and a saved one applies from the
// next start; "Forget my data" asks in the page first, then clears the recent list and says
// the case files are kept; the weekly look for new labels (ADR-0130) is said on the start page before
// its first time, and Settings switches it off. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4189);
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
  const browser = await launchBrowser({ parked: true });
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  // No browser dialog anywhere: a confirm() would fail this check.
  page.on("dialog", (d) => {
    errors.push(`browser dialog: ${d.message()}`);
    void d.dismiss();
  });

  // Something in the recent list, to be forgotten.
  await page.goto(`${BASE}/?mock=1#/tx/fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264`);
  await page.waitForTimeout(1500);
  await page.goto(`${BASE}/?mock=1#/`);
  await page.waitForSelector(".readiness-list");
  const recentBefore = await page.evaluate(() => localStorage.getItem("chaintrail-recent"));
  check(!!recentBefore, "an opened transaction is in the recent list");

  // The start page links to the list, opened; a link to one chain opens its part.
  await page.locator(".readiness").getByRole("link", { name: "Who sees your lookups" }).click();
  await page.locator("#privacy-tron").waitFor({ timeout: 5000 });
  check(page.url().endsWith("#/settings/who-sees") && !(await page.locator("#privacy-tron table").isVisible()), "the start page's link opens the list, a line for each chain");
  await page.evaluate(() => (location.hash = "#/settings/privacy-tron"));
  await page.locator("#privacy-tron table").waitFor({ timeout: 5000 });
  const tron = await page.innerText("#privacy-tron");
  // Host names as words of the text, compared whole (never as substrings of a longer name).
  const hostsIn = (text) => new Set(text.match(/[a-z0-9-]+(?:\.[a-z0-9-]+)+/gi) ?? []);
  const tronHosts = hostsIn(tron);
  check(tronHosts.has("api.trongrid.io") && tronHosts.has("tron-mainnet.g.alchemy.com") && tronHosts.has("api.zan.top"), "the Tron part names TronGrid, Alchemy and ZAN");
  await page.getByText("With your own API key, and the lookups").click();
  await page.evaluate(() => document.querySelectorAll('section[aria-labelledby="who-sees"] details').forEach((d) => (d.open = true)));
  const who = await page.innerText('section[aria-labelledby="who-sees"]');
  const whoHosts = hostsIn(who);
  check(
    ["mempool.space", "blockstream.info", "btcscan.org", "mempool.emzy.de", "eth-mainnet.g.alchemy.com", "mainnet.infura.io", "api.4byte.sourcify.dev", "sanctionslistservice.ofac.treas.gov"].every((h) => whoHosts.has(h)),
    "Who sees your lookups names the hosts of every chain",
  );
  check(who.includes("dashboard") && who.includes("sends no usage data"), "it says a key ties lookups to the account, and that nothing is collected");

  // The proxy: checked, saved, applied from the next start.
  const proxy = page.locator('section[aria-labelledby="proxy"]');
  await proxy.locator("summary").first().click();
  await proxy.getByLabel("Proxy address").fill("ftp://somewhere");
  await proxy.getByRole("button", { name: "Save", exact: true }).click();
  await proxy.locator(".error").waitFor({ timeout: 5000 });
  check(((await proxy.locator(".error").textContent()) ?? "").includes("not a proxy address"), "a proxy of the wrong shape is refused");
  await proxy.getByLabel("Proxy address").fill("socks5h://me:secret@127.0.0.1:9050");
  await proxy.getByRole("button", { name: "Save", exact: true }).click();
  await proxy.getByText("applies when OpenChainTrail starts again").waitFor({ timeout: 5000 });
  check(
    ((await proxy.locator("[data-proxy-pending]").textContent()) ?? "").startsWith("Nothing is sent until OpenChainTrail starts again"),
    "a proxy saved while OpenChainTrail runs: the page says nothing is sent until the next start",
  );
  const proxyText = (await proxy.textContent()) ?? "";
  check(proxyText.includes("socks5h://me:(password hidden)@127.0.0.1:9050") && !proxyText.includes("secret"), "a saved proxy is shown without its password");
  check(!proxyText.includes("This run connects directly"), "it no longer says this run connects directly: nothing goes out around the proxy");
  await proxy.getByRole("button", { name: "Remove proxy" }).click();
  await proxy.getByLabel("Proxy address").waitFor({ timeout: 5000 });
  check(!((await proxy.textContent()) ?? "").includes("127.0.0.1:9050 is saved"), "the proxy can be removed");

  // A saved proxy that could not be used at start: nothing is sent, never "connects directly".
  await page.goto(`${BASE}/?mock=1&proxyunusable=1#/settings`);
  const unusable = page.locator('section[aria-labelledby="proxy"]');
  await unusable.getByText("Nothing is sent").first().waitFor({ timeout: 5000 });
  const unusableText = (await unusable.textContent()) ?? "";
  check(
    unusableText.includes("Nothing is sent: the proxy in Settings cannot be used.") && !unusableText.includes("connects directly"),
    "a proxy that cannot be used is said to stop every request, not to connect directly",
  );
  await page.goto(`${BASE}/?mock=1#/settings`);
  await page.waitForSelector('section[aria-labelledby="forget"]');
  // Settings is the current page once, on its own button, not under More as well (ADR-0085).
  check(
    (await page.locator('.settings-open[aria-current="page"]').count()) === 1 && (await page.locator(".nav-more-open.current").count()) === 0,
    "the top bar marks Settings as the page shown once",
  );

  // Forget my data: asked in the page, then done.
  const forget = page.locator('section[aria-labelledby="forget"]');
  await forget.getByRole("button", { name: "Forget my data…" }).click();
  await page.evaluate(() => localStorage.setItem("chaintrail-draft:case:c1:finding:new", '{"fields":{}}'));
  const drafts = () => page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith("chaintrail-draft:")).length);
  await forget.getByRole("button", { name: "Keep them" }).click();
  check((await drafts()) === 1, "Keep them keeps text not saved yet");
  check(!!(await page.evaluate(() => localStorage.getItem("chaintrail-recent"))), "Keep them forgets nothing");
  await forget.getByRole("button", { name: "Forget my data…" }).click();
  await forget.getByRole("button", { name: "Delete them" }).click();
  await forget.getByText("Forgotten:").waitFor({ timeout: 5000 });
  const done = (await forget.textContent()) ?? "";
  check(done.includes("kept") && done.includes("delete a case from its page"), "it says case files are kept and how to delete them");
  check((await page.evaluate(() => localStorage.getItem("chaintrail-recent"))) === null, "the recent list is cleared");
  check((await drafts()) === 0, "text typed and not saved is deleted");

  // The version check: only on its button, and its host is in the list (ADR-0065).
  const version = page.locator("section#version");
  check((await version.getByRole("status").count()) === 0, "Settings shows no version answer before it is asked for");
  await version.getByRole("button", { name: "Check for a newer version" }).click();
  await version.getByText("You have the latest published version").waitFor({ timeout: 5000 });
  check(((await version.textContent()) ?? "").includes("Its weekly look for new address labels also says whether a newer version is out"), "the version check answers on its button, and Settings says the weekly look names a newer version too");
  check(((await page.locator('section[aria-labelledby="who-sees"]').textContent()) ?? "").includes("api.github.com"), "its host is listed under Who sees your lookups");

  // The weekly look for new address labels (ADR-0130), in the demo's states (`&labels=`).
  const demo = async (state, hash) => {
    await page.goto("about:blank");
    await page.goto(`${BASE}/?mock=1${state ? `&labels=${state}` : ""}${hash}`);
  };
  const line = page.getByRole("region", { name: "New address labels" });
  const panel = page.locator("section#address-labels");
  const look = panel.getByRole("button", { name: "Look for new labels now" });
  const weekly = panel.getByRole("checkbox", { name: "Look for new labels once a week" });
  const words = async (l) => (await l.textContent()) ?? "";

  await demo("", "#/");
  await page.waitForSelector(".readiness-list");
  await page.waitForTimeout(300);
  check((await line.count()) === 0, "the start page says nothing of the weekly look once one has happened");
  await demo("first", "#/");
  await line.waitFor({ timeout: 5000 });
  check(/Once a week OpenChainTrail fetches new address labels.*from the project's page on GitHub, the first time in about an hour.*nothing about you or your lookups/.test(await words(line)), "before the first look the start page says what will be fetched, when, and what is sent");
  const search = await page.getByPlaceholder("Transaction id or address").boundingBox();
  check(search.y < (await line.boundingBox()).y, "the line stands below the search box");
  await line.getByRole("button", { name: "Turn this off" }).click();
  await line.getByText("Switched off").waitFor({ timeout: 5000 });
  check((await line.getByRole("button").count()) === 0, "either button answers the line for good");
  await line.getByRole("link", { name: "Address labels in Settings" }).click();
  await weekly.waitFor({ timeout: 5000 });
  check(!(await weekly.isChecked()) && (await words(panel)).includes("Switched off: it looks only when you ask."), "its link opens the switch in Settings, now off");
  check((await words(version)).includes("The weekly look for new address labels, which also says so, is switched off."), "Version then says nothing is asked without a press");
  await weekly.check();
  await panel.getByText(/It looks (again|for the first time)/).waitFor({ timeout: 5000 });
  check((await words(version)).includes("Its weekly look for new address labels"), "switching it on again is said at once, under Version too");
  await page.goto(`${BASE}/?mock=1&labels=first#/`);
  check((await line.count()) === 0, "the start page does not ask again");
  await demo("first", "#/");
  await line.getByRole("button", { name: "Get them now" }).click();
  await line.getByText("nothing was asked of GitHub").waitFor({ timeout: 5000 });
  check((await words(line)).includes("no newer address labels"), "Get them now says what came of it, and that the demo asked nobody");

  await demo("failed", "#/settings/address-labels");
  await look.waitFor({ timeout: 5000 });
  check(/it did not work this time\. The labels in use stay\. Reason: GitHub has no file/.test(await words(panel)) && (await panel.getByRole("alert").count()) === 0, "a failed look is said calmly, with its reason");
  await look.click();
  await panel.getByText("there was nothing newer").first().waitFor({ timeout: 5000 });
  check((await words(panel.getByRole("status"))).includes("there was nothing newer"), "the button's result is spoken");
  await demo("failed", "#/");
  await page.waitForSelector(".readiness-list");
  check((await line.count()) === 0 && !(await words(page.locator("main, .home").first())).includes("did not work"), "a failure is not said on the start page");

  await demo("version", "#/");
  const newer = page.locator("[data-newer-version]");
  await newer.waitFor({ timeout: 5000 });
  check(/OpenChainTrail 0\.9\.0 is out, published on \d{4}-\d\d-\d\d\./.test(await words(newer)) && (await page.locator("[data-old-copy]").count()) === 0, "a newer version is said on the start page, in place of this version's age");
  await demo("version", "#/settings/version");
  await newer.waitFor({ timeout: 5000 });
  check((await words(panel)).includes("2 of the fetched label lists can be read only by a newer version"), "Settings says how many label lists stay as built in, and names the newer version");

  await demo("served", "#/settings/address-labels");
  await look.waitFor({ timeout: 5000 });
  check((await weekly.count()) === 0 && (await words(panel)).includes("runs in your browser and looks only when you ask"), "a copy in a browser has the button and no switch");
  await demo("none", "#/settings/address-labels");
  await panel.getByText("fetches no new labels").waitFor({ timeout: 5000 });
  check((await panel.getByRole("button").count()) === 0 && (await weekly.count()) === 0, "a build without the key has neither");
  check((await words(version)).includes("only when you press the button") && !(await words(version)).includes("weekly"), "and its Version promises no weekly look");
  await demo("", "#/settings");
  await version.waitFor({ timeout: 5000 });

  // The theme: the system's until chosen; River follows it, the night look being the dark one.
  const theme = () => page.evaluate(() => document.documentElement.dataset.theme);
  const paper = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  check((await theme()) === "light", "the theme is the system's (light here) before a choice");
  const lightPaper = await paper();
  await page.getByRole("radio", { name: "Dark", exact: true }).check();
  check((await theme()) === "dark" && (await paper()) !== lightPaper, "choosing Dark in Settings turns the page dark at once");
  await page.goto(`${BASE}/?mock=1#/trace?txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&vout=1&dir=forward&hops=6&run=1`);
  await page.getByRole("tab", { name: "River", exact: true }).click();
  await page.locator(".river.night").waitFor();
  const night = () => page.evaluate(() => getComputedStyle(document.querySelector(".river.night")).getPropertyValue("--night").trim());
  check((await night()) === "1", "River is drawn as night in the dark theme");
  check((await page.locator("aside.side .keep-actions").getByRole("button", { name: "Save to case…" }).count()) === 1 && (await page.locator("aside.side .keep-actions").getByRole("button", { name: "Report to hand over (PDF)" }).count()) === 1, "Save to case and the report to hand over are first in the results panel (ADR-0089)");
  check((await page.getByRole("button", { name: "Check secondary source" }).count()) === 0, "the second source is not offered at Standard (ADR-0189)");
  await page.goto(`${BASE}/?mock=1#/settings`);
  await page.getByRole("radio", { name: "Light", exact: true }).check();
  check((await theme()) === "light" && (await paper()) === lightPaper, "choosing Light turns it light again");
  await page.goto(`${BASE}/?mock=1#/trace?txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&vout=1&dir=forward&hops=6&run=1`);
  // At the Standard level a trace opens on its Story (ADR-0068): choose River again.
  await page.getByRole("tab", { name: "River", exact: true }).click();
  await page.locator(".river.night").waitFor();
  check((await night()) === "" && (await page.evaluate(() => getComputedStyle(document.querySelector(".river-layer")).backgroundColor)) !== "rgb(4, 8, 18)", "and River is drawn on the page's colours in the light theme");
  await page.goto(`${BASE}/?mock=1#/settings`);
  await page.getByRole("radio", { name: "As the system", exact: true }).check();
  check((await page.evaluate(() => localStorage.getItem("chaintrail-theme"))) === null, "As the system stores no choice");

  check(errors.length === 0, `no console errors or browser dialogs${errors.length ? `: ${errors.slice(0, 2).join(" | ")}` : ""}`);
  await browser.close();
} finally {
  server.kill();
  // The preview server holds its port until it has exited: wait for that (at most 10 s), so a
  // script run next never finds the port taken.
  if (server.exitCode === null && server.signalCode === null) {
    await Promise.race([new Promise((r) => server.once("exit", r)), new Promise((r) => setTimeout(r, 10_000))]);
  }
}
if (failures.length) {
  console.error(`\n${failures.length} problem(s):\n- ${failures.join("\n- ")}`);
  process.exit(1);
}
console.log("\nPrivacy checks passed.");
