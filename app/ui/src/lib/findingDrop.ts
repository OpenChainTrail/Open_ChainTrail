// Dragging records into the open case's findings (ADR-0036 stage 2's findings, from the trace
// board): a point of the graph, a lead of the list or a transfer of the route table is
// picked up, and the findings tray over the board takes it, into a finding already there or a
// new one. What is added is a record (an address, a transaction, a saved trace's lead): the
// finding says nothing more than before about it; the investigator writes the rest.
//
// The keyboard way is "Add to a finding…" in the details of a selection (`MemoryActions`).

import type { Chain, RecordRef } from "../api/types";
import { shortId } from "./format";
import type { MLead, MNode } from "./model";
import { itemRecord, sameRecord } from "./memory";

/** What is being dragged: the records it adds and how the tray names it. */
export interface Dragged {
  records: RecordRef[];
  /** "address bc1q…xyz", "lead 3 (Binance)", "transaction 9f2c…01ab". */
  name: string;
}

/** The type the board's drags carry (HTML drag and drop), with `Dragged` as JSON. */
export const DRAG_TYPE = "application/x-chaintrail-records";

/** A new finding, as a drop target. Findings already there are named by their id. */
export const NEW_FINDING = "new";

/** What a point of the graph adds: its address (or, for a transaction or swap, the
 * transaction), and the lead ending there when the trace is saved in the open case. A point
 * standing for others (a group, a run) or for another chain adds nothing. */
export function nodeDragged(n: MNode, savedTrace: string | null): Dragged | null {
  if (n.kind === "remote") return null;
  const records: RecordRef[] = [];
  let name: string;
  if (n.address) {
    records.push(itemRecord(n.chain, "address", n.address));
    name = `address ${shortId(n.address)}`;
  } else if (n.txid) {
    records.push(itemRecord(n.chain, "transaction", n.txid));
    name = `transaction ${shortId(n.txid)}`;
  } else return null;
  if (n.lead && savedTrace) records.push({ kind: "lead", trace: savedTrace, lead: n.lead.index });
  return { records, name };
}

/** What a lead of the list adds: the lead itself when the trace is saved in the open case,
 * and where it ends (its address, else the transaction holding the funds). */
export function leadDragged(chain: Chain, lead: MLead, index: number, savedTrace: string | null): Dragged | null {
  const records: RecordRef[] = [];
  if (savedTrace) records.push({ kind: "lead", trace: savedTrace, lead: index });
  if (lead.address) records.push(itemRecord(chain, "address", lead.address));
  else if (lead.txid) records.push(itemRecord(chain, "transaction", lead.txid));
  if (records.length === 0) return null;
  return { records, name: `lead ${index + 1}${lead.address ? ` (${shortId(lead.address)})` : ""}` };
}

/** What a transfer adds: its transaction. */
export function transferDragged(chain: Chain, txid: string): Dragged {
  return { records: [itemRecord(chain, "transaction", txid)], name: `transaction ${shortId(txid)}` };
}

/** A finding's records with `add` after them, each record once, in the order first given. */
export function withRecords(records: readonly RecordRef[], add: readonly RecordRef[]): RecordRef[] {
  const out = [...records];
  for (const r of add) if (!out.some((x) => sameRecord(x, r))) out.push(r);
  return out;
}

/** The title a new finding gets from what was dropped (the investigator renames it). */
export function newFindingTitle(d: Dragged): string {
  return `About ${d.name}`;
}

function isRecord(v: unknown): v is RecordRef {
  const r = v as Record<string, unknown> | null;
  if (!r || typeof r !== "object" || typeof r.kind !== "string") return false;
  const s = (k: string) => typeof r[k] === "string" && (r[k] as string).length > 0;
  switch (r.kind) {
    case "address":
      return s("chain") && s("address");
    case "transaction":
      return s("chain") && s("txid");
    case "trace":
      return s("trace");
    case "lead":
      return s("trace") && typeof r.lead === "number" && Number.isInteger(r.lead) && r.lead >= 0;
    case "finding":
      return s("finding");
    default:
      return false;
  }
}

/** A drag's data read back; null when it is not ours or not whole (a drag from another window). */
export function parseDragged(text: string): Dragged | null {
  try {
    const v = JSON.parse(text) as Partial<Dragged> | null;
    if (!v || typeof v.name !== "string" || !Array.isArray(v.records) || v.records.length === 0) return null;
    if (!v.records.every(isRecord)) return null;
    return { name: v.name, records: v.records };
  } catch {
    return null;
  }
}

// ---- The drag under way -----------------------------------------------------------------
// One drag at a time in the window. The tray shows while there is one; a drag of the graph's
// points (Cytoscape's own, not the browser's) reports here where the pointer is.

export interface DragState {
  dragged: Dragged;
  /** The drop target under the pointer: a finding's id or `NEW_FINDING`. */
  over: string | null;
}

let state: DragState | null = null;
const listeners = new Set<(s: DragState | null) => void>();
let dropHandler: ((target: string, dragged: Dragged) => void) | null = null;

function set(next: DragState | null) {
  state = next;
  for (const l of listeners) l(state);
}

export const drag = {
  current: (): DragState | null => state,
  start(dragged: Dragged) {
    set({ dragged, over: null });
  },
  over(target: string | null) {
    if (state && state.over !== target) set({ ...state, over: target });
  },
  end() {
    if (state) set(null);
  },
  /** Drop on `target` what is dragged (or `dragged`): false when nothing takes it (no tray). */
  drop(target: string, dragged: Dragged | null = state?.dragged ?? null): boolean {
    const h = dropHandler;
    if (!h || !dragged) return false;
    h(target, dragged);
    return true;
  },
  /** The tray's handler of drops; one at a time (the board shows one tray). */
  onDrop(h: (target: string, dragged: Dragged) => void): () => void {
    dropHandler = h;
    return () => {
      if (dropHandler === h) dropHandler = null;
    };
  },
  subscribe(l: (s: DragState | null) => void): () => void {
    listeners.add(l);
    return () => listeners.delete(l);
  },
};

/** The attribute that marks a drop target in the tray (its value: a finding's id or `NEW_FINDING`). */
export const DROP_ATTR = "data-drop-finding";

/** The drop target at a point of the window, if any (for drags the browser does not run). */
export function targetAt(x: number, y: number): string | null {
  if (typeof document === "undefined" || !document.elementsFromPoint) return null;
  for (const el of document.elementsFromPoint(x, y)) {
    const t = el.closest(`[${DROP_ATTR}]`);
    if (t) return t.getAttribute(DROP_ATTR);
  }
  return null;
}
