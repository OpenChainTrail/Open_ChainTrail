// The seeds of the documented cases the start page offers (`views/Home.tsx`): court and FBI
// cases, not the person's own payment. The Story says "your" money only of a trace that is not one
// of them (ADR-0089); `documented.test.ts` keeps this list and the start page's cards the same.

import { CRIME_CATEGORIES } from "./meaning";
import type { MLabelSeen, MLead, Trace } from "./model";
import { labelName } from "./names";

export const DOCUMENTED_SEEDS: ReadonlySet<string> = new Set([
  "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264",
  "3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd",
  "7e5e0fe385dc7d1659b4cb091229ce697efb551faf26a036ea5d2a414617d3a8",
  "0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b",
  "06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23",
  "80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6",
]);

/** Whether a trace starts from one of the documented cases' transactions ("txid:vout" or
 * "hash → address (asset)" as the report writes its seed). */
export function isDocumentedCase(seed: string): boolean {
  const id = seed.split(/[:\s]/)[0]?.toLowerCase() ?? "";
  return DOCUMENTED_SEEDS.has(id);
}

/** Whether a forward trace's money was sent from an address a label calls sanctioned or links
 * to crime (the view's `label_notes.senders`): such a trace follows a perpetrator's funds, so
 * the Story never says "your" of it. A victim's own payment is sent from the victim's wallet;
 * a label on the address they paid changes nothing here. A label, read as one: it only chooses
 * "the" over "your". */
export function sentFromFlagged(t: Pick<Trace, "direction" | "source">): boolean {
  if (t.direction !== "forward") return false;
  return (t.source.view.label_notes?.senders ?? []).some((l) => l.category === "sanctioned" || CRIME_CATEGORIES.has(l.category));
}

/** What a case's document says about an address a trace of it can reach. */
export interface DocumentClaim {
  address: string;
  /** The name the document itself gives this address, where no label carries it ("Entity A"). */
  called?: string;
  /** In the document's own words where it has them, with the paragraph. */
  says: string;
}

export interface CaseDocument {
  /** The document, as a report would cite it. */
  document: string;
  /** What kind of paper it is, in a word: "complaint". */
  paper: string;
  /** One sentence for the screen: what the document says of the addresses, as its claim. */
  short: string;
  /** Said in place of `short`, which speaks of where the trace stopped, where the trace went on past
   * every address the document names. */
  shortPassed?: string;
  claims: DocumentClaim[];
}

/** For the documented cases whose trace ends at addresses the built-in labels may not name in
 * the recording: what the court document itself says about them. Written by hand from the
 * documents (read 2026-12-20); each is the document's claim, an allegation, never a finding of
 * the trace, and is shown marked as such. */
const DOCUMENTS: Record<string, CaseDocument> = {
  "3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd": {
    paper: "complaint",
    document: "Complaint for forfeiture, United States v. Approximately 69,370 Bitcoin (N.D. Cal. 3:20-cv-07811), paragraphs 15 to 17",
    short: "The forfeiture complaint says the two addresses this trace goes back to received the bitcoin from Silk Road, and that it appears to have been stolen from the market.",
    claims: [
      {
        address: "1BBqjKsYuLEUE9Y5WzdbzCtYzCiQgHqtPN",
        says: "One of the two addresses to which, the complaint says, “54 transactions … were sent from Bitcoin addresses controlled by Silk Road” (paragraph 15); the transfers “appear to represent Bitcoin that was stolen from Silk Road” (paragraph 16).",
      },
      {
        address: "1BADznNF3W1gi47R65MQs754KB7zTaGuYZ",
        says: "The other of those two addresses (paragraph 15), with the same allegation (paragraph 16).",
      },
      {
        address: "1HQ3Go3ggs8pFnXuHVHRytPCq5fGG8Hbhx",
        says: "The address the two “sent 69,471.082201” BTC to on about 9 April 2013 (paragraph 17), and from which the government seized about 69,370 BTC in November 2020 (paragraph 1).",
      },
    ],
  },
  fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264: {
    paper: "affidavit",
    document: "Affidavit in support of a seizure warrant, N.D. Cal. 3:21-mj-70945-LB, paragraphs 28 to 34",
    shortPassed: "The seizure affidavit says 63.7 BTC of the ransom was transferred to the address it calls the “Subject Address”, which this trace reached and went past, and that the FBI holds its private key.",
    short: "The seizure affidavit calls the address most of this stopped at the “Subject Address”, and says the FBI holds its private key.",
    claims: [
      {
        address: "bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq",
        says: "The affidavit says 69.60422177 BTC, including 63.7 BTC of the ransom, “was transferred to” the address it calls the “Subject Address” (paragraph 33), whose private key the FBI holds. The affidavit prints only the end of the address; matching it to this address is this project's reading.",
      },
    ],
  },
  "80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6": {
    paper: "complaint",
    document: "Verified complaint, United States v. All USD Tether held in ten TRON addresses (S.D.N.Y. 1:26-cv-08010), paragraphs 44 and 51",
    short: "This trace goes back through the address the complaint calls “Entity A”: the complaint says the USDT came from there, by way of pass-through addresses.",
    claims: [
      {
        address: "TWzSiPtNaievW4n7ibFNkVK2ZSPkKBqchq",
        called: "Entity A",
        says: "The complaint says the frozen addresses “received large incoming transfers of USDT that were sent from the TWzSi Entity A address, by way of pass-through addresses” (paragraph 51c). It prints only the first characters of the address (“TWzSi”, paragraph 44); matching them to this address is this project's reading.",
      },
    ],
  },
};

/** What the case's document says about the addresses this trace reached (its ends, then the
 * points on the way), or null: not a documented case, or none of its addresses is in the trace. */
export function documentSays(seed: string, reached: Iterable<string>, ends?: Iterable<string>): CaseDocument | null {
  const id = seed.split(/[:\s]/)[0]?.toLowerCase() ?? "";
  const doc = DOCUMENTS[id];
  if (!doc) return null;
  const at = new Set(reached);
  const claims = doc.claims.filter((c) => at.has(c.address));
  if (claims.length === 0) return null;
  // A sentence about where most of the trace stopped is said only of a trace most of which did
  // stop there (`mostStoppedAt`): one taken further goes through the address, or leaves a small
  // part at it, and its answer is about other ends.
  const stopped = ends === undefined ? null : new Set(ends);
  const short = doc.shortPassed && stopped !== null && !claims.some((c) => stopped.has(c.address)) ? doc.shortPassed : doc.short;
  return { ...doc, short, claims };
}

/** The name a documented case's own document gives an address, or null. The document's word, never a
 * label: wherever it stands it says whose name it is ("the address the complaint calls “Entity A”"). */
export function calledInDocument(seed: string, address: string | null): { called: string; paper: string } | null {
  const doc = address === null ? undefined : DOCUMENTS[seed.split(/[:\s]/)[0]?.toLowerCase() ?? ""];
  const called = doc?.claims.find((c) => c.address === address)?.called;
  return doc && called ? { called, paper: doc.paper } : null;
}

/** The addresses at which more than half of the traced amount stopped (at most one). */
export function mostStoppedAt(t: { leads: readonly { address: string | null; equiv: bigint }[]; shareBase: bigint }): string[] {
  const by = new Map<string, bigint>();
  for (const l of t.leads) if (l.address) by.set(l.address, (by.get(l.address) ?? 0n) + l.equiv);
  return [...by].filter(([, v]) => v * 2n > t.shareBase).map(([a]) => a);
}

/** Where the label that names an end is read from the same court document as another label of the
 * trace (the address paid, in a documented case): said beside it, since the two agreeing is one source,
 * not two. Null otherwise. The document is known by its number, which every label read from one carries. */
export function sameDocumentNote(t: Pick<Trace, "labelsSeen" | "startLabels">, l: Pick<MLead, "claim" | "address" | "stopLabel"> | undefined): string | null {
  const document = (c: MLabelSeen["claim"]) => (c.kind === "attribution" && c.url && (c.url.startsWith("document-") || c.source.startsWith("court-")) ? c.url : null);
  const claim = l?.stopLabel?.claim ?? l?.claim;
  const url = claim ? document(claim) : null;
  if (!url || !l) return null;
  const entity = t.labelsSeen.find((x) => x.address === l.address && document(x.claim) === url)?.entity;
  const others = [...t.startLabels, ...t.labelsSeen].filter((x) => x.address !== l.address && x.entity !== entity && document(x.claim) === url);
  if (others.length === 0) return null;
  return `The label ${entity ? `${labelName(entity)} ` : ""}rests on the same record as this case: the two are one statement, so neither confirms the other.`;
}
