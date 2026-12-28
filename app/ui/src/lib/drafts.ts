// Text a person has typed and not saved yet: findings, notes, the details for a report's first
// page. It is kept on this computer as it is typed, so leaving the page, closing the window or a
// crash loses nothing, and it is back in its box the next time that box opens. It goes when it is
// saved, when the person discards it, with its case, and with "Forget my data".

import { holdsWalletSecret } from "./secretWords";

const PREFIX = "chaintrail-draft:";

/** Where the browser's storage cannot be used, drafts live as long as the window. */
const memory = new Map<string, string>();

function storage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

/** The draft kept under `key`, or null. */
export function readDraft<T>(key: string): T | null {
  let text: string | null | undefined;
  try {
    text = storage()?.getItem(PREFIX + key);
  } catch {
    text = null;
  }
  text ??= memory.get(key);
  if (!text) return null;
  try {
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}

/** Every text inside a draft. */
function texts(v: unknown): string[] {
  if (typeof v === "string") return [v];
  return v && typeof v === "object" ? Object.values(v).flatMap(texts) : [];
}

const secretIn = (draft: unknown) => texts(draft).some(holdsWalletSecret);

/** Keeps `draft` under `key`; null drops it. A text with what looks like a wallet's recovery phrase or key in it
 * is not kept, and what was kept of it before goes. */
export function keepDraft(key: string, draft: unknown): void {
  const text = draft === null || secretIn(draft) ? null : JSON.stringify(draft);
  memory.delete(key);
  try {
    const s = storage();
    if (!s) throw new Error("no storage");
    if (text === null) s.removeItem(PREFIX + key);
    else s.setItem(PREFIX + key, text);
  } catch {
    if (text !== null) memory.set(key, text);
  }
}

/** Drops every draft whose key starts with `start`; all of them without one. */
export function dropDrafts(start = ""): void {
  for (const k of [...memory.keys()]) if (k.startsWith(start)) memory.delete(k);
  try {
    const s = storage();
    if (!s) return;
    const keys = Array.from({ length: s.length }, (_, i) => s.key(i));
    for (const k of keys) if (k?.startsWith(PREFIX + start)) s.removeItem(k);
  } catch {
    // Nothing can be read there, so nothing was kept there.
  }
}

/** The keys of a case's drafts all start with this, so they go when the case does. */
export const caseDrafts = (id: string) => `case:${id}:`;
export const findingDraft = (caseId: string, finding?: string) => `${caseDrafts(caseId)}finding:${finding ?? "new"}`;

const DRAFT_KEPT = "Kept on this computer as you type.";
const DRAFT_SECRET =
  "Not kept as you type: this text has what looks like a wallet's recovery phrase or private key in it. Take it out before you save, and move what is left in that wallet to a new one.";
/** Whether what is typed is being kept, in words. */
export const draftSays = (draft: unknown) => (secretIn(draft) ? DRAFT_SECRET : DRAFT_KEPT);
export const DRAFT_BACK = "This is what you typed before and had not saved.";
