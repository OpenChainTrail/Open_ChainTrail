// What every browser check shares: the browser it starts and the port its server takes.
//   CT_E2E_BROWSER=<path>     that browser instead of Playwright's own (the build machines' is older)
//   CT_E2E_PORT_SHIFT=<n>     added to each script's own port, so two checkouts can run side by side

import { chromium } from "playwright";

/** `port`, moved by CT_E2E_PORT_SHIFT. */
export function e2ePort(port) {
  const shift = Number(process.env.CT_E2E_PORT_SHIFT ?? 0);
  if (!Number.isInteger(shift) || shift < 0 || port + shift > 65_535) throw new Error("CT_E2E_PORT_SHIFT must be a whole number, 0 or more");
  return port + shift;
}

/** Starts the browser CT_E2E_BROWSER names, or Playwright's own, with the script's own options.
 * `parked`: its pages show the parked views too (Route, River and 3D, ADR-0186), which no level of the
 * app shows: for the checks that keep their code working. What people see is `tabs.e2e.mjs`'s. */
export async function launchBrowser({ parked = false, ...options } = {}) {
  const executablePath = process.env.CT_E2E_BROWSER;
  const browser = await chromium.launch(executablePath ? { ...options, executablePath } : options);
  if (!parked) return browser;
  for (const open of ["newPage", "newContext"]) {
    const plain = browser[open].bind(browser);
    browser[open] = async (...args) => {
      const made = await plain(...args);
      await made.addInitScript(() => {
        // An empty page has no storage.
        if (location.protocol !== "about:") localStorage.setItem("chaintrail-parked-views", "1");
      });
      return made;
    };
  }
  return browser;
}

/** Shows the "Graph" or the "Story" of a trace: by its tab where there are tabs (Advanced, or the
 * parked views), else by the button that leads from the one to the other (ADR-0201). */
export async function showView(page, name) {
  const tab = page.getByRole("tab", { name, exact: true });
  const button = page.locator(`[data-view-switch="${name.toLowerCase()}"]`);
  await tab.or(page.locator("[data-view-switch]")).first().waitFor({ timeout: 30_000 });
  if ((await tab.count()) > 0) await tab.click();
  // Without its button the page already shows it.
  else if ((await button.count()) > 0) await button.first().click();
}

/** Opens the steps in words, folded under the picture of the route (ADR-0201); where no picture is drawn they stand open. */
export async function openSteps(page) {
  await page.locator(".story-steps").first().waitFor({ state: "attached", timeout: 30_000 });
  const fold = page.locator("details.story-by-step:not([open]) > summary");
  if ((await fold.count()) > 0) await fold.first().click();
}
