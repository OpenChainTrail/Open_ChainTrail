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

/** Starts the browser CT_E2E_BROWSER names, or Playwright's own, with the script's own options. */
export function launchBrowser(options = {}) {
  const executablePath = process.env.CT_E2E_BROWSER;
  return chromium.launch(executablePath ? { ...options, executablePath } : options);
}
