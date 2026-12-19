// "What you can do now" (review gaps, stage 4): for each kind of end a trace can reach, a few
// plain sentences for a victim on what to do next, and the details to give. Written from the
// lead's own claim: a label is called a label, a behaviour-found service "likely", and nothing
// here says more than the lead does. The Story view and the lead details both show it.
//
// Also here: the one sentence said when the paid address is a busy collection wallet, whether a
// lead may offer "Look one step past the sweep", what that short trace found, and, for backward
// traces, the main sources and the addresses the funds passed through.

import { crossFacts } from "./cross";
import { formatShare, formatUnitsShort, formatUtc, shortId } from "./format";
import { CRIME_CATEGORIES, categoryName, historyLimit } from "./meaning";
import { type MLead, type Trace, isAllocated } from "./model";
import { serviceTransfers } from "./routeTable";

/** The kinds of end, for the advice. */
export type EndingKind =
  | "exchange_named"
  /** Not labelled itself, but found to pay into (or be swept with) a labelled exchange. */
  | "exchange_likely"
  | "service_named"
  /** Funds sent to a contract, which pools them. */
  | "contract"
  | "service_likely"
  | "mixer"
  | "bridge"
  | "flagged"
  | "at_rest"
  | "limit"
  | "stopped"
  | "origin";

export interface Detail {
  label: string;
  value: string;
}

export interface NextSteps {
  kind: EndingKind;
  /** What to do, in order; one sentence each. */
  steps: string[];
  /** Said once, before the steps, when the paid address is a busy collection wallet. */
  busyNote: string | null;
  /** What to give the exchange, the service or the police. */
  give: Detail[];
  /** Offer "Look one step past the sweep" (a behaviour-found service, forward). */
  lookPast: boolean;
}

/** Of those, the ones whose address collects from many people. */
const BUSY = new Set(["service.busy_address", "service.busy_wallet"]);
/** Of those, the ones a short trace past the sweep can help with. */
const SWEEP = new Set([
  "service.busy_address",
  "service.busy_wallet",
  "service.deposit_address",
  "account.deposit_address",
  "service.tx_shape",
]);

function heuristic(l: MLead): string | null {
  return l.claim.kind === "inference" ? l.claim.heuristic : null;
}

/** Which kind of end a lead is, for the advice. */
export function endingKind(l: MLead): EndingKind {
  switch (l.kind.kind) {
    case "at_rest":
      return "at_rest";
    case "mined":
    case "burned":
      return "origin";
    case "unexplored":
      return l.kind.stop.reason === "hop_limit" || l.kind.stop.reason === "budget" ? "limit" : "stopped";
    case "endpoint":
      if (l.category === "mixer") return "mixer";
      if (l.category === "bridge" || (l.bridgeExits?.length ?? 0) > 0) return "bridge";
      if (l.category === "sanctioned" || (l.category && CRIME_CATEGORIES.has(l.category))) return "flagged";
      if (l.claim.kind === "attribution") return l.category === "exchange" ? "exchange_named" : "service_named";
      if (heuristic(l) === "account.contract") return "contract";
      if (l.category === "exchange") return "exchange_likely";
      return "service_likely";
  }
}

/** The sentence for a busy collection wallet, or null. */
export function busyWalletNote(l: MLead, forward = true): string | null {
  const h = heuristic(l);
  if (l.kind.kind !== "endpoint" || !h || !BUSY.has(h)) return null;
  return forward
    ? "The address paid looks like a busy collection wallet: it receives from very many people, so which customer these funds belong to is only in the service's own records."
    : "The address the funds came from looks like a busy service wallet: it pays very many people, so whose account sent them is only in the service's own records.";
}

/** Whether a lead offers "Look one step past the sweep". */
export function offersLookPast(t: Trace, l: MLead): boolean {
  const h = heuristic(l);
  // Unnamed only: a lead already tied to a labelled exchange has its name.
  const unnamed = l.category === null || l.category === "unknown_service";
  // On Ethereum and Tron a short trace from a busy wallet has to read that wallet's whole
  // history, which is past the trace's limit or spreads the funds over everything it paid:
  // it cannot name anyone, so it is not offered there (ADR-0066). A deposit address's sweep
  // is short to read, and a Bitcoin coin is followed by its own spend however busy the wallet.
  if (t.chain !== "bitcoin" && h === "service.busy_wallet") return false;
  return t.direction === "forward" && l.kind.kind === "endpoint" && unnamed && !!h && SWEEP.has(h);
}

function amountText(t: Trace, l: MLead): string {
  const amount = `${formatUnitsShort(l.amount, l.asset.decimals)} ${l.asset.symbol}`;
  return isAllocated(t, l) ? `${amount} (a share counted by the allocation rule, not an exact on-chain amount)` : amount;
}

function details(t: Trace, l: MLead, index: number): Detail[] {
  const out: Detail[] = [];
  if (l.address) out.push({ label: "Address", value: l.address });
  // The transfers the service itself recorded: into its address going forward, out of it going
  // backward. The lead's own id is a fallback only (on Bitcoin it names the coin, which going
  // backward is when the service's wallet was funded, not when it paid out).
  const rows = index >= 0 ? serviceTransfers(t, index) : [];
  const backward = t.direction === "backward";
  if (rows.length > 0) {
    const ids = [...new Set(rows.map((r) => r.txid))];
    out.push({
      label: backward ? (ids.length > 1 ? "Transactions out of this address" : "Transaction out of this address") : ids.length > 1 ? "Transactions into this address" : "Transaction into this address",
      value: ids.length > 3 ? `${ids.slice(0, 3).join(", ")} and ${ids.length - 3} more (in the route)` : ids.join(", "),
    });
    const times = rows.flatMap((r) => (r.time !== null ? [r.time] : []));
    if (times.length > 0) {
      const lo = Math.min(...times);
      const hi = Math.max(...times);
      out.push({ label: "Time", value: lo === hi ? formatUtc(lo) : `${formatUtc(lo)} to ${formatUtc(hi)}` });
    }
  } else {
    if (l.txid) out.push({ label: "Transaction", value: l.txid });
    if (l.first_time !== null) out.push({ label: "Time", value: formatUtc(l.first_time) });
  }
  out.push({ label: "Amount", value: amountText(t, l) });
  return out;
}

/** What a victim can do at this end, in plain words. */
export function nextSteps(t: Trace, l: MLead): NextSteps {
  const kind = endingKind(l);
  const forward = t.direction === "forward";
  const name = l.title;
  const steps: string[] = [];
  // Not every trace is about a theft (a sanction, a ransom, a seizure): said for the reader whose it is (review 5).
  const police = "If these funds were stolen or taken in a scam, report it to the police and give them a report of this trace (the Export menu above the trace, then PDF) with the details below.";
  switch (kind) {
    case "exchange_named":
      if (forward) {
        steps.push(
          `Contact ${name}'s compliance or law-enforcement team (exchanges list a contact for this on their website) and ask them to look at this deposit and, if they can, hold the funds.`,
          police + " The police can ask the exchange who holds the account.",
          `The name is a label (${l.claim.kind === "attribution" ? l.claim.source : "a label pack"}), a lead and not proof: the exchange can confirm whether the address is theirs.`,
        );
      } else {
        steps.push(
          `The funds came from an address labelled ${name}. The exchange's records can show whose account sent them; the police can ask for them with this report.`,
          "The name is a label, a lead and not proof.",
        );
      }
      break;
    case "exchange_likely": {
      const who = /^Likely (.+?) \(/.exec(name)?.[1] ?? "the exchange";
      const conf = l.claim.kind === "inference" ? ` (inferred, ${l.claim.confidence} confidence)` : "";
      steps.push(
        forward
          ? `The address is not labelled itself, but how it moved the funds ties it to an address labelled ${who}${conf}: it is likely ${who}'s deposit address. Contact ${who}'s compliance or law-enforcement team and ask them to look at this deposit.`
          : `The funds likely came from ${who}${conf}: the address is tied to one labelled ${who} by how it moved funds. Its records may show who sent them.`,
        police,
        "This is a lead, not proof: the exchange can confirm whether the address is theirs.",
      );
      break;
    }
    case "contract":
      steps.push(
        "The funds were sent to a contract, which pools what it receives: the trail cannot be followed reliably past it.",
        police + " Give the contract's address too.",
      );
      break;
    case "service_named":
      steps.push(
        forward
          ? `Contact ${name}'s support or compliance team and ask them to look at this transfer.`
          : `The funds came from an address labelled ${name}; its records may show who sent them.`,
        police,
        "The name is a label, a lead and not proof.",
      );
      break;
    case "service_likely":
      steps.push(
        forward
          ? "The funds reached what looks like a service (an exchange or similar), but no label names it."
          : "The funds came from what looks like a service (an exchange or similar), but no label names it.",
        police,
        "The police may be able to find out which service this is: commercial analytics firms they work with hold names that free sources do not, and the service's own records say whose account was credited.",
      );
      if (offersLookPast(t, l))
        steps.push("You can also look one step past the sweep: a short new trace from here that may reach a labelled exchange.");
      break;
    case "mixer":
      steps.push(
        forward
          ? "The funds went into a mixer, which pools many people's funds: the trail cannot be followed reliably past it."
          : "The funds came out of a mixer: where they were before cannot be traced reliably.",
        police + " Investigators sometimes follow mixers by other means.",
      );
      break;
    case "bridge": {
      const arrived = (l.bridgeExits ?? []).find((e) => crossFacts(e).status === "arrived");
      steps.push(
        arrived
          ? "The funds crossed to another chain through a bridge: the trail goes on there. Use “Continue on …” in the details to follow it."
          : forward
            ? "The funds went into a bridge to another chain. Where they arrived is not read here, so the trail stops for this trace."
            : "The funds came through a bridge from another chain; the trail stops here for this trace.",
        police + " Give the bridge's name too.",
      );
      if (l.claim.kind === "attribution") steps.push(`“${name}” is a label (${l.claim.source}): a lead, not proof.`);
      break;
    }
    case "flagged":
      steps.push(
        forward
          ? `The funds reached an address that a named source lists (${l.category ? categoryName(l.category).toLowerCase() : "flagged"}): ${name}.`
          : `The funds came from an address that a named source lists (${l.category ? categoryName(l.category).toLowerCase() : "flagged"}): ${name}.`,
        police + " Say which list or source names it (shown with the label).",
        "A listing is a lead, not proof of who controls the address.",
      );
      break;
    case "at_rest":
      steps.push(
        "The funds are still at this address, so a freeze may still be possible. Act quickly: they can move at any time.",
        l.asset.contract
          ? "If the address belongs to a service, or the token's issuer can freeze tokens, use “For a freeze request” in the details to copy what to send them."
          : "If the address belongs to a service, use “For a freeze request” in the details to copy what to send them.",
        police,
      );
      break;
    case "limit":
      steps.push(
        forward
          ? "The trace stopped at its limit here, not at the end of the trail: continue from there with “Trace onward from here”."
          : "The trace stopped at its limit here, not at the start of the trail: trace further back from there.",
      );
      break;
    case "stopped":
      if (l.kind.kind === "unexplored" && historyLimit(l.kind.stop))
        steps.push(
          "This address has more movements than the trace reads, so the funds were not followed through it. Tracing again with the same settings gives the same result.",
          "It behaves like a service's busy wallet: give this address and the payment into it to the police with the report. Only the service's own records say whose account was credited.",
        );
      else steps.push("The trail could not be followed past here. Give this point to the police with the report; they may have other sources.");
      break;
    case "origin":
      steps.push(
        l.kind.kind === "burned"
          ? "These funds were destroyed (burned): there is nothing further to follow."
          : "These funds were newly created here (mined or issued): the trail starts at this point.",
      );
      break;
  }
  return { kind, steps, busyNote: busyWalletNote(l, forward), give: kind === "origin" || kind === "limit" ? [] : details(t, l, t.leads.indexOf(l)), lookPast: offersLookPast(t, l) };
}

/** What "Look one step past the sweep" found: a labelled exchange or not. A lead, never a fact. */
export interface LookPastResult {
  reached: boolean;
  text: string;
  /** The exchanges reached, largest first (indexes into `Trace.leads`). */
  leads: number[];
}

export function lookPastResult(t: Trace): LookPastResult {
  const leads = t.leads
    .map((l, i) => [l, i] as const)
    .filter(([l]) => l.kind.kind === "endpoint" && l.category === "exchange" && l.claim.kind === "attribution")
    .sort(([a], [b]) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0))
    .map(([, i]) => i);
  if (leads.length === 0) {
    // The short trace took no step: its start has more movements than it reads.
    const busy = t.leads.some((l) => l.kind.kind === "unexplored" && historyLimit(l.kind.stop) !== null);
    return {
      reached: false,
      leads,
      text: busy
        ? "This wallet is too busy for a short look past it: it has more movements than the trace reads, so no step was taken and trying again gives the same result. The service stays unnamed here; the police or the service's records may still identify it."
        : "One step past the sweep, no labelled exchange was reached. The service stays unnamed here; the police or the service's records may still identify it.",
    };
  }
  const names = [...new Set(leads.map((i) => t.leads[i]!.title))];
  const share = formatShare(
    leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n),
    t.seedAmount,
  );
  return {
    reached: true,
    leads,
    text: `One step past the sweep, ${share} of what this short trace followed reached ${names.length === 1 ? "an address" : "addresses"} labelled ${names.join(", ")}. A service pools many customers' funds, so this is a lead to give the exchange and the police, not proof that these are your funds.`,
  };
}

/** One address in the backward summary. */
export interface Carrier {
  address: string;
  name: string;
  share: string;
  equiv: bigint;
}

export interface BackwardSummary {
  /** The largest sources (leads), largest first; at most three. */
  sources: Carrier[];
  /** Addresses the funds passed through, by how much of them they carried; at most three. */
  through: Carrier[];
  text: string;
}

/** Pass-throughs below this share of the traced amount are not named. */
export const PASS_THROUGH_MIN_PERCENT = 10n;

function nameOf(t: Trace, address: string): string {
  const n = t.graph.nodes.find((x) => x.address === address && x.entity);
  const short = shortId(address, 8, 6);
  return n?.entity ? `${n.entity} (${short})` : short;
}

/** Backward traces: where most of the funds came from and what they passed through. */
export function backwardSummary(t: Trace): BackwardSummary | null {
  if (t.direction !== "backward" || t.seedAmount <= 0n) return null;
  const bySource = new Map<string, bigint>();
  for (const l of t.leads) {
    const key = l.address ?? l.txid;
    if (key) bySource.set(key, (bySource.get(key) ?? 0n) + l.equiv);
  }
  const sorted = (m: Map<string, bigint>) => [...m].sort((a, b) => (b[1] > a[1] ? 1 : b[1] < a[1] ? -1 : a[0] < b[0] ? -1 : 1));
  const sources = sorted(bySource)
    .slice(0, 3)
    .map(([address, equiv]) => ({ address, equiv, share: formatShare(equiv, t.seedAmount), name: nameOf(t, address) }));
  // What an address carried is the larger of what came in and what went out (one side can be
  // cut by the limits), never more than the seed.
  const ins = new Map<string, bigint>();
  const outs = new Map<string, bigint>();
  for (const f of t.flows) {
    if (f.to) ins.set(f.to, (ins.get(f.to) ?? 0n) + f.equiv);
    if (f.from) outs.set(f.from, (outs.get(f.from) ?? 0n) + f.equiv);
  }
  const seedTo = t.graph.nodes.find((n) => n.seed)?.address ?? null;
  const leadAt = new Set(t.leads.map((l) => l.address).filter(Boolean));
  const carried = new Map<string, bigint>();
  for (const [a, i] of ins) {
    if (a === seedTo || leadAt.has(a)) continue;
    // Backward, an address the trace read funds into (not the seed's, not an end) passed them
    // on towards the seed, even where that step is the seed transfer itself (not a flow).
    const o = outs.get(a) ?? 0n;
    const c = i > o ? i : o;
    carried.set(a, c > t.seedAmount ? t.seedAmount : c);
  }
  const through = sorted(carried)
    .filter(([, c]) => c * 100n >= t.seedAmount * PASS_THROUGH_MIN_PERCENT)
    .slice(0, 3)
    .map(([address, equiv]) => ({ address, equiv, share: formatShare(equiv, t.seedAmount), name: nameOf(t, address) }));
  const list = (cs: Carrier[]) => cs.map((c) => `${c.name}, ${c.share}`).join("; ");
  const parts: string[] = [];
  if (sources.length > 0) parts.push(`The largest sources found: ${list(sources)}.`);
  if (through.length > 0) parts.push(`Most of the funds passed through: ${list(through)}.`);
  if (parts.length === 0) return null;
  return { sources, through, text: parts.join(" ") };
}
