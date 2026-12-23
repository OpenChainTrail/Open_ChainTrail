// Which ChainTrail made a report, exactly: its version and the commit it was built from, so that
// two copies of one version can be told apart. The version is the running program's, not the
// trace's own (a saved trace can be older; its record says what made it).

import type { StatusView } from "../api/types";
import { status } from "./export";

/** "0.1.0, build 67e3288"; the version alone where its build did not know the commit. A test
 * build's own mark ("+test.67e3288") says the same commit and is left out beside it. */
export function versionText(version: string, build: string | null | undefined): string {
  return build ? `${version.replace(/\+test\..*$/, "")}, build ${build}` : version;
}

export function statusVersion(s: Pick<StatusView, "version" | "build"> | null): string | null {
  return s ? versionText(s.version, s.build) : null;
}

/** The running ChainTrail, for a report's cover and file details; nothing where it cannot be asked. */
export async function madeWith(): Promise<{ app: string } | Record<string, never>> {
  const app = statusVersion(await status());
  return app ? { app } : {};
}
