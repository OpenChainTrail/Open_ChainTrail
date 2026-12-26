// Every page of the demo at three window widths, in both themes: no table is wider than the
// card it stands in,
// and the text keeps the contrast WCAG 2.2 AA asks for (4.5:1; 3:1 for large text), computed from
// the colours in force, not from the stylesheet's names.
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const PORT = e2ePort(4187);
const BASE = `http://localhost:${PORT}`;
const HASH = "0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635";
const TX = `chain=ethereum&hash=${HASH}&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&token=0xdac17f958d2ee523a2206206994597c13d831ec7&dir=forward&run=1`;
const PAGES = {
  start: ["/", "h1"],
  "Ethereum address": ["/ethereum/address/0x742b115424ccda93d9228ca9aa56ec2442b94ca9", "table"],
  "Ethereum address with token payments": ["/ethereum/address/0x57efff6c3ef1891662c04adfd0fb92aeda736456", "table"],
  "Ethereum contract": ["/ethereum/address/0x6462149ea1322246a0a0d92cadcea01b36fb30f9", "table"],
  "Tron address": ["/tron/address/TL192dbA29m2pyaug7m7gHCurzGbzFnLEx", "table"],
  "Bitcoin address": ["/address/bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq", "table"],
  "Ethereum transaction": [`/ethereum/tx/${HASH}`, "table"],
  "Bitcoin transaction": ["/tx/9ba4d3ca2a4eb3b2d1b1e8b2ff0a3b4bb1c7bb3f9b0f7a0fd1b0a6a5e7c3d2f1", ".panel"],
  "trace form": ["/trace", "form"],
  "account trace": [`/trace?${TX}`, ".story-headline"],
  settings: ["/settings", "table"],
  labels: ["/labels", ".panel"],
  accuracy: ["/accuracy", "h1"],
  glossary: ["/glossary", "h1"],
  "wallets compared": ["/connect?a=121PfQFAbJWbGEpfCfMPrtVRwa776jvoWn,126hYM5ueRNjeiSdQGUXDEzNwG2PSfR98J&run=1", ".connect-answer"],
  cases: ["/cases", "h1"],
};

const problems = [];
const check = (ok, what) => {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) problems.push(what);
};

/** In the page: tables wider than the content box of what holds them (one that scrolls by itself is fine). */
function wideTables() {
  return [...document.querySelectorAll("table")].flatMap((t) => {
    const card = t.closest(".panel, .card, section, .page-inner") ?? t.parentElement;
    if (t.closest(".table-scroll") || t.getClientRects().length === 0) return [];
    const s = getComputedStyle(card);
    const right = card.getBoundingClientRect().right - parseFloat(s.paddingRight) - parseFloat(s.borderRightWidth);
    const over = Math.round(t.getBoundingClientRect().right - right);
    return over > 1 ? [`${t.className} ${over} px past its card`] : [];
  });
}

/** In the page: pieces of text whose contrast with what is behind them is too low. */
function lowContrast() {
  const canvas = Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true });
  const rgba = (c) => {
    canvas.clearRect(0, 0, 1, 1);
    canvas.fillStyle = c;
    canvas.fillRect(0, 0, 1, 1);
    const [r, g, b, a] = canvas.getImageData(0, 0, 1, 1).data;
    return [r, g, b, a / 255];
  };
  const over = (top, under) => [0, 1, 2].map((i) => top[i] * top[3] + under[i] * (1 - top[3])).concat(1);
  const lum = ([r, g, b]) => {
    const f = (v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
  };
  const found = new Set();
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const text = n.textContent.trim();
    const el = n.parentElement;
    if (!text || !el || el.closest(".sr-only, svg, canvas, [disabled], [aria-disabled=true], option, script, style")) continue;
    if (!el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    const box = el.getBoundingClientRect();
    if (box.width < 2 || box.height < 2) continue;
    const s = getComputedStyle(el);
    let behind = null;
    let faded = 1;
    const layers = [];
    for (let e = el; e; e = e.parentElement) {
      const cs = getComputedStyle(e);
      faded *= Number(cs.opacity);
      // A picture or a gradient behind the text cannot be read from the styles.
      if (cs.backgroundImage !== "none") break;
      const bg = rgba(cs.backgroundColor);
      if (bg[3] > 0) layers.push(bg);
      if (bg[3] === 1) {
        behind = layers.reverse().reduce((under, top) => (under ? over(top, under) : top), null);
        break;
      }
    }
    if (!behind) continue;
    const ink = rgba(s.color);
    ink[3] *= faded;
    const [a, b] = [lum(over(ink, behind)), lum(behind)];
    const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    const size = parseFloat(s.fontSize);
    const large = size >= 24 || (size >= 18.66 && Number(s.fontWeight) >= 700);
    if (ratio + 0.005 < (large ? 3 : 4.5)) found.add(`"${text.slice(0, 40)}" ${ratio.toFixed(2)}:1 (${el.className || el.tagName.toLowerCase()})`);
  }
  return [...found];
}

const server = spawn(process.execPath, ["node_modules/vite/bin/vite.js", "preview", "--port", String(PORT), "--strictPort"], { cwd: fileURLToPath(new URL("..", import.meta.url)), stdio: "ignore" });
try {
  for (let i = 0; i < 100; i++) {
    if (await fetch(BASE).then((r) => r.ok, () => false)) break;
    await new Promise((r) => setTimeout(r, 100));
  }
  const browser = await launchBrowser();
  const runs = [
    [1440, "light"],
    [1280, "dark"],
    [1024, "light"],
    [800, "light"],
  ];
  await Promise.all(
    runs.map(async ([width, theme]) => {
      const page = await browser.newPage({ viewport: { width, height: 900 }, colorScheme: theme });
      for (const [name, [path, ready]] of Object.entries(PAGES)) {
        await page.goto("about:blank");
        await page.goto(`${BASE}/?mock=1#${path}`);
        // The lists of hosts are folded: opened, so that their tables are measured.
        if (name === "settings") {
          await page.locator("table").first().waitFor({ state: "attached", timeout: 15000 }).catch(() => undefined);
          await page.locator("details").evaluateAll((all) => all.forEach((d) => (d.open = true)));
        }
        const there = await page.locator(`${ready}:visible`).first().waitFor({ timeout: 15000 }).then(() => true, () => false);
        await page.waitForTimeout(150);
        const wide = await page.evaluate(wideTables);
        const faint = await page.evaluate(lowContrast);
        check(there && wide.length === 0, `${name}, ${width} px: every table stays inside its card${wide.length ? `: ${wide.join("; ")}` : there ? "" : ": the page did not open"}`);
        check(faint.length === 0, `${name}, ${width} px, ${theme}: every text has its contrast${faint.length ? `: ${faint.slice(0, 8).join("; ")}` : ""}`);
      }
      await page.close();
    }),
  );

  // An address's label and payments show while the slower reads of it still run (ADR-0124).
  const early = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  await early.goto(`${BASE}/?mock=1&late=1#/ethereum/address/0x742b115424ccda93d9228ca9aa56ec2442b94ca9`);
  await early.locator("table.activity:visible").first().waitFor({ timeout: 15000 });
  check(
    (await early.getByText("Reading its balance").count()) === 1 && (await early.getByRole("heading", { name: "Who owns it" }).count()) === 1,
    "an Ethereum address shows its label and payments while its balance and freeze lists are still read",
  );
  await early.getByText("Issuer freeze lists now").waitFor({ timeout: 15000 });
  check((await early.getByText("ETH balance").count()) === 1 && (await early.locator(".page .progress").count()) === 0, "and the rest when it comes");
  await early.close();

  // A big trace opens on the graph in time a person waits for: the largest recorded example, from
  // opening its page to the graph standing still. The limit leaves room for a slow test machine.
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const from = Date.now();
  await page.goto(`${BASE}/?mock=1#/trace?txid=f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16&dir=forward&run=1`);
  await page.locator(".story-headline").first().waitFor({ timeout: 30000 });
  const answer = Date.now() - from;
  await page.getByRole("tab", { name: "Graph", exact: true }).click();
  await page.locator(".graph-layer canvas").first().waitFor({ state: "attached", timeout: 30000 });
  // The layout runs on the page's own thread: once two frames pass, it is done and drawn.
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  const drawn = Date.now() - from;
  check(answer < 10_000, `the largest example trace shows its answer in ${(answer / 1000).toFixed(1)} s (at most 10)`);
  check(drawn < 15_000, `and its graph in ${(drawn / 1000).toFixed(1)} s (at most 15)`);
  await browser.close();
} finally {
  server.kill();
  if (server.exitCode === null) await Promise.race([new Promise((r) => server.once("exit", r)), new Promise((r) => setTimeout(r, 10_000))]);
}
if (problems.length) {
  console.log(`\n${problems.length} problem(s)`);
  process.exit(1);
}
