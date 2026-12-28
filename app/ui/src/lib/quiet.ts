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

/** What a sentence that is taken out warned of, in general words: a warning is never lost with its source. */
const WARNED: readonly (readonly [RegExp, string])[] = [
  [/another chain/, "The address was given this name on another chain."],
  [/sender of an attack transaction/, "This address sent an attack transaction."],
  [/OpenChainTrail's own match/, "That this address goes by this name is OpenChainTrail's own match."],
  [/the service's wallet or the thief's/, "It can be the service's own wallet or the thief's."],
  [/held then|may have retired/, "This was so when the name was recorded; the wallet may have been retired since."],
  [/out of date/, "The name may be out of date."],
  [/a single report/, "It rests on a single report."],
  [/cannot be checked|could not check/, "It could not be checked."],
  [/has not checked|not checked against the chain/, "We have not checked it ourselves."],
  [/who controls (?:it|the address)/, "It is not a finding about who controls the address."],
  [/not a court finding/, "It is not a court finding."],
];

/** Sentences that speak of a list, a post or a note no longer shown, said so that they stand alone (or not at all). */
const ALONE: readonly (readonly [RegExp, string])[] = [
  [/^It does not say how it knows\.$/, ""],
  [/^The wallet this address is in is named for the reason given with the label\.$/, ""],
  [/^The sample states no source for a name, so this project could not check it\.$/, "It could not be checked."],
  [/^Such a list can also hold a wallet the exchange keeps/, "The wallet may be one the exchange keeps"],
  [/and such a rule can join/, "and grouping addresses can join"],
  [/^Most addresses of such a wallet are/, "Most addresses of an exchange's wallet are"],
  [/: the address passed the test its note names\./, "."],
  [/^The statement is the FBI's; it is/, "This is an official statement; it is"],
  [/^The post names no chain: .*$/, "Which chain it was on is OpenChainTrail's own reading."],
  [/^(\w+) listed this address among its hot and cold wallets on (.+)\.$/, "This was one of $1's wallets on $2."],
  [/^(\w+) said in (\w+ \d{4}), in a reply to .*, that these addresses are institutional addresses it uses\.$/, "This was one of $1's institutional addresses in $2."],
  [/, as the source of its open-source app names it\./, "."],
  [/^A \d{4} comparison of CoinJoin wallets lists this address as one that took part/, "This address is thought to have taken part"],
];

/** A label's warning without the sentences that say who gave the name; what those warned of is said in general. */
export function quietCaution(caution: string, category: unknown, basis: unknown = null): string {
  const all = caution.match(/[^.!?]+(?:\.(?=\S)[^.!?]*)*[.!?]+(?:\s+|$)|[^.!?]+$/g)?.map((s) => s.trim()) ?? [caution];
  const alone = (s: string) => ALONE.reduce((said, [what, instead]) => said.replace(what, instead), s);
  const named = all.filter((s) => alone(s) === s && NAMES_A_SOURCE.test(s));
  const kept = all.filter((s) => !named.includes(s)).map(alone).filter((s) => s !== "");
  if (named.length === 0) return kept.join(" ");
  const warned = WARNED.filter(([what, said]) => named.some((s) => what.test(s)) && !kept.some((s) => what.test(s) || s === said)).map(([, said]) => said);
  // Never said of an address the company did confirm, nor of an official act.
  const sure = basis === "entity_published" || basis === "official_act" || kept.some((s) => /not (?:been )?confirmed/i.test(s));
  return (basis === "entity_published" ? [...kept, ...warned] : [...(sure ? [] : [unconfirmed(category)]), ...warned, ...kept]).join(" ");
}

/** What a label's note warns of: whose role it is, and whose address it may be besides. The rest of a note says how the
 * name was found, and is not shown. */
function noteWarns(note: unknown): string[] {
  if (typeof note !== "string") return [];
  const role = /names it as the address of (an? [\w ]+) in a criminal judgment: that is the customer's role, not the exchange's/.exec(note)?.[1];
  const said = note
    .split(/(?<=\.)\s+|;\s+/)
    .map((s) => s.trim().replace(/\.$/, ""))
    .filter((s) => /\bmay (?:be|also|serve|hold)\b|^A payment processor:|^Not the exchange \w+$/.test(s) && !NAMES_A_SOURCE.test(s) && !/built-in|\bpacks?\b|\bnamed\b|https?:|[(){}[\]]|\w{26,}/.test(s))
    .map((s) => `${s.charAt(0).toUpperCase()}${s.slice(1)}.`);
  return [...(role ? [`A criminal judgment names it as the address of ${role}: that is the customer's role, not the exchange's.`] : []), ...new Set(said)];
}

/** Whether the label's two dates are those of a sanctions listing its warning tells of, not of the name itself. */
function datesOfAListing(l: Obj): boolean {
  return typeof l.caution === "string" && typeof l.listed_from === "string" && typeof l.listed_to === "string" && /\blisted\b.*\bremoved\b/.test(l.caution) && l.caution.includes(l.listed_from) && l.caution.includes(l.listed_to);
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
  const said = [typeof l.caution === "string" ? quietCaution(l.caution, l.category, l.basis) : "", ...noteWarns(l.note)].filter((x) => x !== "").join(" ");
  const caution = said || (typeof l.caution === "string" ? null : l.caution);
  return {
    ...l,
    pack: reference(l.pack as string),
    source: "",
    note: null,
    // Told apart only where that is what is known (a listing) or whose finding it is (ours).
    basis: l.basis === "official_act" || l.basis === "derived" || l.basis === "ledger" ? l.basis : null,
    ...("caution" in l || said ? { caution } : {}),
    ...(datesOfAListing(l) ? { listed_from: null, listed_to: null } : {}),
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
    const document = typeof url !== "string" ? {} : REFERENCE.test(url) ? { url } : source.startsWith("court-") ? { url: `document-${hash(url)}` } : {};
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
