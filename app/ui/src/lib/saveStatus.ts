// Whether the investigator's work reached the case files (ADR-0036, stage 1): every command
// that changes a case passes through here, so the top bar can say "Saving…", "Saved" or
// "Not saved" whatever page made the change. Reads never change it.

import { useEffect, useState } from "react";

/** Commands that write a case (crates/ct-service/src/cases.rs). */
export const CASE_WRITES: ReadonlySet<string> = new Set([
  "case_create",
  "case_update",
  "case_delete",
  "case_add_trace",
  "case_update_trace",
  "case_remove_trace",
  "case_annotate",
  "case_import",
  "case_set_workspace",
  "case_save_finding",
  "case_remove_finding",
  "case_add_bookmark",
  "case_remove_bookmark",
]);

/** Writes of the board's layout only (which view, where the bars are): their success never
 * clears a failure of the investigator's own content, a note or a finding (audit UI-8). */
export const LAYOUT_WRITES: ReadonlySet<string> = new Set(["case_set_workspace"]);

export type SaveStatus =
  | { state: "idle" }
  | { state: "saving" }
  | { state: "saved"; at: number }
  | { state: "failed"; message: string; at: number };

let pending = 0;
/** Writes are numbered as they start; a success clears a failure only if it started after it,
 * and a content failure only a content write's success. */
let started = 0;
type Failure = { seq: number; status: SaveStatus };
let contentFailure: Failure | null = null;
let layoutFailure: Failure | null = null;
let lastOk = 0;
let lastContentOk = 0;

/** The failure still to show, the later one if both stand. */
function standing(): SaveStatus | null {
  const c = contentFailure && contentFailure.seq > lastContentOk ? contentFailure : null;
  const l = layoutFailure && layoutFailure.seq > lastOk ? layoutFailure : null;
  const f = c && l ? (c.seq > l.seq ? c : l) : (c ?? l);
  return f?.status ?? null;
}
let status: SaveStatus = { state: "idle" };
const listeners = new Set<(s: SaveStatus) => void>();

function set(s: SaveStatus): void {
  status = s;
  for (const l of listeners) l(s);
}

export function saveStatus(): SaveStatus {
  return status;
}

/** Runs a case write and reports it. The last write to finish sets the result, except that a
 * failure stays shown until a write started after it succeeds; a failed content write (anything
 * but a layout write) only until a content write does (audit UI-8). */
export async function trackSave<T>(write: () => Promise<T>, content = true): Promise<T> {
  const seq = ++started;
  pending++;
  set({ state: "saving" });
  try {
    const r = await write();
    pending--;
    lastOk = Math.max(lastOk, seq);
    if (content) lastContentOk = Math.max(lastContentOk, seq);
    if (pending === 0) set(standing() ?? { state: "saved", at: Date.now() });
    return r;
  } catch (e) {
    pending--;
    const failed: SaveStatus = { state: "failed", message: e instanceof Error ? e.message : String((e as { message?: unknown })?.message ?? e), at: Date.now() };
    if (content) {
      if (!contentFailure || seq > contentFailure.seq) contentFailure = { seq, status: failed };
    } else if (!layoutFailure || seq > layoutFailure.seq) layoutFailure = { seq, status: failed };
    set(failed);
    throw e;
  }
}

/** For tests. */
export function resetSaveStatus(): void {
  pending = 0;
  started = 0;
  contentFailure = null;
  layoutFailure = null;
  lastOk = 0;
  lastContentOk = 0;
  set({ state: "idle" });
}

export function useSaveStatus(): SaveStatus {
  const [s, setS] = useState(status);
  useEffect(() => {
    listeners.add(setS);
    setS(status);
    return () => {
      listeners.delete(setS);
    };
  }, []);
  return s;
}
