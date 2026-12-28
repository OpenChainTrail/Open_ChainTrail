// Where a name comes from is kept in the project's own records and never shown (ADR-0170): a screen, a report or a
// saved file says what a wallet is thought to be, whether that is a label or an inference, and how sure it is.
//
// This is the one place that takes it out: every answer passes here on its way in (`api/client.ts`) and every trace
// again as it becomes the model (`lib/model.ts`), so no page can print what it never holds. The program gets its own
// object back when one is sent to it again (`asReceived`), so a saved trace is byte for byte the one it made.
//
// What stays: the person's own labels as they typed them, a sanctions listing (it is the finding, with the list and its
// dates), what was read on the blockchain, and every warning that matters without naming anyone.

import type { EntityCategory, LabelView } from "../api/types";

type Obj = Record<string, unknown>;

const quieted = new WeakMap<object, object>();
const received = new WeakMap<object, object>();

/** The pack of the person's own labels (`ct_labels::USER_PACK_ID`). */
const OWN = "user";

/** FNV-1a, 32 bits: a short reference that tells two lists apart and says nothing about either. */
function hash(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193) >>> 0;
  return h.toString(16).padStart(8, "0");
}

const SANCTIONS: Readonly<Record<string, string>> = { "ofac-sdn": "sanctions-us", "eu-sanctions": "sanctions-eu", "uk-sanctions": "sanctions-uk" };
const REFERENCE = /^(?:(?:label|court|document)-[0-9a-f]{8}|sanctions-(?:us|eu|uk))$/;

/** A list's id as a reference of ours: the same for the same list, so that records still find each other. */
export function reference(pack: string): string {
  if (pack === OWN || pack === "" || REFERENCE.test(pack)) return pack;
  return SANCTIONS[pack] ?? `${pack.startsWith("court-") ? "court" : "label"}-${hash(pack)}`;
}

/** Words that say who gave a name, in a caution or a role written before ADR-0170. */
const NAMES_A_SOURCE =
  /Arkham|Etherscan|sister explorer|block explorer|Tronscan|WalletExplorer|GraphSense|DefiLlama|Codatta|Ransomwhere|CryptoScamDB|OSS Directory|CourtListener|third party|public pages?|\bresearch|\bthesis\b|\bdata ?set\b|news report|blog post|open repository|published|publishes|Press and|Forum posts|the explorer's|\bIts file\b|\bthe tag\b|\bA tag\b|\bthe site\b|in the note\b|with the label\b/i;

/** Labels whose holder can be asked: a company, a service or a pool. */
const NOT_COMPANIES: ReadonlySet<string> = new Set<EntityCategory>(["scam", "ransomware", "hack", "darknet", "terrorist_financing", "forfeiture", "sanctioned", "individual"] as EntityCategory[]);

function unconfirmed(category: unknown): string {
  return typeof category === "string" && NOT_COMPANIES.has(category) ? "This name has not been confirmed." : "The company has not confirmed that this address is its own.";
}

/** A label's warning without the sentences that say who gave the name; what those warned of is said in general. */
export function quietCaution(caution: string, category: unknown, confirmed = false): string {
  const all = caution.match(/[^.!?]+(?:\.(?=\S)[^.!?]*)*[.!?]+(?:\s+|$)|[^.!?]+$/g)?.map((s) => s.trim()) ?? [caution];
  const kept = all.filter((s) => !NAMES_A_SOURCE.test(s));
  if (kept.length === all.length) return caution;
  // Never said of an address the company did confirm.
  return [...(confirmed || kept.some((s) => /not confirmed/.test(s)) ? [] : [unconfirmed(category)]), ...kept].join(" ");
}

/** One line of what an inference rests on, without the list a label is from, its date and its address. */
export function quietText(text: string): string {
  return text
    .replace(/(\blabelled(?: [^;]+?)?) by (?!its key)[a-z0-9][\w.-]*(?: \(as of [^)]*\))?(?:: (?:https?:\/\/[^\s;]+|[^;]*))?(?=$|;)/g, "$1")
    .replace(/ \(list [a-z0-9._-]+(?:, counted [^)]*)?\)/g, "")
    .replace(/(carries the label of [^;]*?) \([^()]*\)$/, "$1");
}

function quietLabel(l: Obj): Obj {
  if (l.pack === OWN || l.basis === "user") return l;
  const caution = typeof l.caution === "string" ? quietCaution(l.caution, l.category, l.basis === "entity_published") || null : l.caution;
  return {
    ...l,
    pack: reference(l.pack as string),
    source: "",
    note: null,
    // Told apart only where that is what is known (a listing) or whose finding it is (ours).
    basis: l.basis === "official_act" || l.basis === "derived" || l.basis === "ledger" ? l.basis : null,
    ...("caution" in l ? { caution } : {}),
    role: typeof l.role === "string" && (NAMES_A_SOURCE.test(l.role) || /^tagged\b/.test(l.role)) ? null : l.role,
    ...(l.named_by ? { named_by: GROUPED } : {}),
  };
}

/** In place of who grouped a wallet's addresses: that its name is a group's. */
export const GROUPED = "a group of addresses";

/** One object, its own fields only. Unchanged ones come back as they are. */
function quietFields(o: Obj): Obj {
  if (typeof o.pack === "string" && typeof o.entity === "string") return "confidence" in o ? quietLabel(o) : { ...o, pack: reference(o.pack) };
  if (o.kind === "attribution" && typeof o.source === "string") {
    if (o.source === OWN) return o;
    const { url, ...rest } = o;
    const source = reference(o.source);
    // Two labels read from one court document are one voice, not two: the reference keeps that.
    const document = source.startsWith("court-") && typeof url === "string" ? { url: REFERENCE.test(url) ? url : `document-${hash(url)}` } : {};
    return { ...rest, source, ...document };
  }
  if (typeof o.text === "string" && Array.isArray(o.sources) && "ask" in o) return o.sources.length === 0 ? o : { ...o, sources: [] };
  if (Array.isArray(o.evidence)) {
    const evidence = o.evidence.map((e) => (typeof e === "string" ? quietText(e) : (e as unknown)));
    return evidence.every((e, i) => e === (o.evidence as unknown[])[i]) ? o : { ...o, evidence };
  }
  if (Array.isArray(o.packs) && "digest" in o) {
    const packs = (o.packs as Obj[]).map((p) => (typeof p.id === "string" && p.id !== OWN ? { ...p, id: reference(p.id), ...("title" in p ? { title: "" } : {}), ...("file" in p ? { file: null } : {}) } : p));
    return { ...o, packs };
  }
  if ("corrected" in o && o.corrected && Array.isArray((o.corrected as Obj).packs))
    return { ...o, corrected: { ...(o.corrected as Obj), packs: ((o.corrected as Obj).packs as string[]).map(reference) } };
  if (typeof o.contract_name_source === "string") return { ...o, contract_name_source: null };
  // A list of the label data itself (the Labels page): its size alone.
  if (typeof o.licence === "string" && typeof o.title === "string" && o.id !== OWN) return { ...o, id: reference(String(o.id)), title: "", source: "", licence: "" };
  // The list a contract's code or a fee payer was counted in.
  if (typeof o.pays === "string" && "contracts" in o && typeof o.source === "string") return { ...o, source: "" };
  if (typeof o.lender === "string" && typeof o.list === "string") return { ...o, list: "" };
  return o;
}

/** The value without where its names come from; the same object where there was nothing to take out. */
export function quiet<T>(value: T): T {
  if (value === null || typeof value !== "object") return value;
  const had = quieted.get(value);
  if (had) return had as T;
  let out: object;
  if (Array.isArray(value)) {
    const items = value.map((x) => quiet(x as unknown));
    out = items.every((x, i) => x === value[i]) ? value : items;
  } else {
    const own = quietFields(value as Obj);
    let changed = own !== value;
    const next: Obj = {};
    for (const [k, v] of Object.entries(own)) {
      const q = quiet(v);
      if (q !== v) changed = true;
      next[k] = q;
    }
    out = changed ? next : value;
  }
  quieted.set(value, out);
  if (out !== value) {
    quieted.set(out, out);
    received.set(out, value);
  }
  return out as T;
}

/** What the program sent, where `value` is that without its sources; else `value` itself. */
export function asReceived(value: object): object {
  return received.get(value) ?? value;
}

/** Whether the company itself stands behind the label: no word on how sure the name is is needed then. */
export function isConfirmed(label: LabelView): boolean {
  return (asReceived(label) as LabelView).basis === "entity_published";
}

/** Whether a label is a sanctions list's own entry (a match of ours to a listed company is not). */
export function isListing(label: Pick<LabelView, "pack">): boolean {
  return reference(label.pack).startsWith("sanctions-");
}

/** Whether a sanctions label says which list it is on: "the US sanctions list". */
export function sanctionsList(label: Pick<LabelView, "pack">): string {
  const which = { "sanctions-us": "the US sanctions list", "sanctions-eu": "the EU sanctions list", "sanctions-uk": "the UK sanctions list" }[reference(label.pack)];
  return which ?? "a sanctions list";
}
