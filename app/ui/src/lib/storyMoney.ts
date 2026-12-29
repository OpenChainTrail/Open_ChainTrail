// The Story's answer in the person's own money (ADR-0089): "About 1,685 of your 2,000 USDT
// reached …". Before, a victim read "87.60% reached services: 84.26% at ones no
// label names …" three times and still asked what happened to their 2,000 USDT.
//
// It is said only where the trace starts from the person's own payment: a forward trace of a
// whole payment, not one taken on from another trace (a continuation, a share, a look past a
// service). A backward trace, and a trace past a service, keep the answer in shares
// (`storyAnswer`). Nothing is worked out here that the bars do not say: each amount is a bar's
// (or, for services some named and some not, a part of that bar's) seed equivalent, rounded and
// said as "about". The words keep what is certain apart from what is a share or a label: a label
// is "labelled", a service found by behaviour "behaves like" one, "possibly" where a label is
// only a possibility; where amounts are shares the Story says so beside the headline (`sharesNote`).

import { behaviourWords } from "./leadNames";
import { formatInt, formatShare, formatUnits, formatUnitsShort } from "./format";
import { categoryName } from "./meaning";
import type { Trace } from "./model";
import { labelName, quoted, shortLabel } from "./names";
import type { PastService } from "./nextSteps";
import { heldAfterSwap } from "./swaps";
import { BATCH_WALLETS, type Outcome, type StoryAnswer, allAcross, answerName, mostlyOneExchange, mostlyOneService, namedEnds, oneExchange, oneService, unnamedService } from "./story";

export interface MoneyAnswer {
  /** The largest end in the person's money: "About 1,685 of your 2,000 USDT reached …". */
  headline: string;
  /** One sentence: that share of the payment, then the next ends in money, largest first. */
  line: string;
  /** The same end at a glance (ADR-0167): "Most of the money likely reached Changelly, a swap service." */
  short: string;
  /** That end's own figure, under it: "About 6.889 of the 8.73 BTC paid", and its share. */
  figure: { amount: string; share: string };
}

/** Whether the trace starts from the person's own payment: forward from a transaction, all of
 * what it paid, not taken on from another trace (a continuation's share or mixing, a trail it
 * continues, a look past a service). */
export function fromOwnPayment(t: Trace, past: PastService): boolean {
  return (
    t.direction === "forward" &&
    // Several starts are a case's payments, said by their count and sum (ADR-0095).
    t.starts.length <= 1 &&
    past === null &&
    t.config.seedShare === null &&
    t.config.mixedIn === null &&
    t.config.continuedFrom === null &&
    t.seedAmount > 0n
  );
}

/** An amount said as "about": four significant digits, whole units from 1,000 up, trailing
 * zeros dropped ("1,685", "58.29", "0.05017"). Integer maths only. */
export function aboutUnits(value: bigint, decimals: number): string {
  if (value <= 0n) return "0";
  const one = 10n ** BigInt(decimals);
  const whole = value / one;
  let keep: number;
  if (whole >= 1000n) keep = 0;
  else if (whole > 0n) keep = 4 - whole.toString().length;
  else keep = decimals - value.toString().length + 4;
  keep = Math.max(0, Math.min(keep, decimals));
  const unit = 10n ** BigInt(decimals - keep);
  const rounded = (value + unit / 2n) / unit;
  const scale = 10n ** BigInt(keep);
  const frac = keep > 0 ? (rounded % scale).toString().padStart(keep, "0").replace(/0+$/, "") : "";
  return `${formatInt(rounded / scale)}${frac ? `.${frac}` : ""}`;
}

/** The payment's own amount, as the person knows it: two decimals at 1 or more, every decimal
 * below, trailing zeros dropped ("2,000", "43,700.5", "0.050165"). */
export function paidUnits(value: bigint, decimals: number): string {
  const one = 10n ** BigInt(decimals);
  // An amount of ether can have 18 decimals: past eight nobody knows it by them.
  const exact = formatUnits(value, decimals, 0);
  if (value < one && (exact.split(".")[1]?.length ?? 0) > 8) return aboutUnits(value, decimals);
  const s = value >= one ? formatUnitsShort(value, decimals) : exact;
  return s.includes(".") ? s.replace(/\.?0+$/, "") : s;
}

/** A part of the answer: its amount and its words, the headline's and a list's. */
interface Point {
  equiv: bigint;
  /** After the amount, in the headline: "reached addresses labelled or detected as exchanges". */
  phrase: string;
  /** The same in a list of the other ends (no semicolon inside). */
  brief: string;
}

const EXCHANGES = "reached addresses labelled or detected as exchanges";
const EXCHANGES_BRIEF = "reached exchanges (labelled or detected)";

const sum = (t: Trace, leads: number[]) => leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n);

/** A bar as the parts the money answer says: services some named and some not in their parts
 * (largest first), every other bar as itself. */
function points(t: Trace, o: Outcome, labelled: Map<string, string>): Point[] {
  if (o.named)
    return [
      o.named.count > 1
        ? {
            equiv: o.equiv,
            phrase: `stopped at ${o.named.count} addresses that labels name and was not followed further`,
            brief: `stopped at ${o.named.count} addresses that labels name`,
          }
        : {
            equiv: o.equiv,
            phrase: `stopped at ${o.named.addresses > 1 ? `${o.named.addresses} addresses` : "an address"} labelled ${labelName(o.named.entity)} and was not followed further`,
            brief: `stopped at ${o.named.addresses > 1 ? `${o.named.addresses} addresses` : "an address"} labelled ${labelName(o.named.entity)}`,
          },
    ];
  switch (o.group) {
    case "exchange": {
      const one = oneExchange(t, o.leads);
      const most = mostlyOneExchange(t, o.leads);
      if (most)
        return [
          { equiv: sum(t, most.leads), phrase: `reached ${most.one}`, brief: `reached ${most.one}` },
          { equiv: sum(t, most.others), phrase: "reached other exchanges (labelled or detected)", brief: "reached other exchanges (labelled or detected)" },
        ];
      return [
        one
          ? { equiv: o.equiv, phrase: `reached ${one}`, brief: `reached ${one}` }
          : { equiv: o.equiv, phrase: EXCHANGES, brief: EXCHANGES_BRIEF },
      ];
    }
    case "contract": {
      const across = allAcross(t, o.leads);
      if (across)
        return [
          {
            equiv: o.equiv,
            phrase: `was paid into a contract, which sent ${across === "all" ? "it" : "a part of it"} on to another chain in the same transaction`,
            brief: `was paid into a contract, which sent ${across === "all" ? "it" : "a part of it"} on to another chain`,
          },
        ];
      return [
        {
          equiv: o.equiv,
          phrase: "was paid into a contract, a program that pools many people's funds, where it cannot be followed further reliably",
          brief: "was paid into a contract",
        },
      ];
    }
    case "mixer": {
      const one = namedEnds(t, o.leads);
      if (one) return [{ equiv: o.equiv, phrase: `reached ${one}, where it cannot be followed reliably`, brief: `reached ${one}` }];
      return [{ equiv: o.equiv, phrase: "went into a mixer, where it cannot be followed reliably", brief: "went into a mixer" }];
    }
    case "flagged": {
      const one = namedEnds(t, o.leads);
      return [
        {
          equiv: o.equiv,
          phrase: one ? `reached ${one}` : "reached addresses on sanctions lists or that a label links to crime",
          brief: one ? `reached ${one.replace("; a label, not a finding", "")}` : "reached sanctioned or crime-linked addresses",
        },
      ];
    }
    case "held":
      return [{ equiv: o.equiv, phrase: "is still held where it arrived", brief: "is still held where it arrived" }];
    case "swapped": {
      const phrase = heldAfterSwap(t, o.leads) ?? "went into swap services";
      return [{ equiv: o.equiv, phrase, brief: phrase }];
    }
    case "open":
      return [{ equiv: o.equiv, phrase: "was not followed further", brief: "was not followed further" }];
    case "origin":
      return [{ equiv: o.equiv, phrase: "was destroyed (burned)", brief: "was destroyed (burned)" }];
    case "past_chain":
      return [
        {
          equiv: o.equiv,
          phrase: "went on through what is possibly a service's payout chain (inferred); if it is one, the ends after it are other people's money",
          brief: "went on through what is possibly a service's payout chain (inferred)",
        },
      ];
    case "busy":
      return [
        {
          equiv: o.equiv,
          phrase: "reached busy wallets, owner unknown: perhaps a service's, such as an exchange's, but only how busy they are says so",
          brief: "reached busy wallets, owner unknown",
        },
      ];
    case "batches":
      return [{ equiv: o.equiv, phrase: `reached ${BATCH_WALLETS}`, brief: "reached a wallet that pays many people in batches, owner unknown" }];
    case "service":
      return servicePoints(t, o, labelled);
  }
}

function servicePoints(t: Trace, o: Outcome, labelled: Map<string, string>): Point[] {
  const unnamed = o.leads.filter((i) => unnamedService(t.leads[i]!) && !labelled.has(t.leads[i]!.address ?? ""));
  const possibly = o.leads.filter((i) => unnamedService(t.leads[i]!) && labelled.has(t.leads[i]!.address ?? ""));
  const named = o.leads.filter((i) => !unnamedService(t.leads[i]!));
  const out: Point[] = [];
  if (unnamed.length > 0)
    out.push({
      equiv: sum(t, unnamed),
      phrase: "reached wallets that behave like a service (an exchange or similar); no label names them",
      brief: "reached unnamed wallets that behave like a service",
    });
  if (possibly.length > 0) {
    const entities = [...new Set(possibly.map((i) => labelled.get(t.leads[i]!.address ?? "")!))];
    const one = entities.length === 1 ? quoted(shortLabel(entities[0]!)) : null;
    const first = t.leads[possibly[0]!]!;
    out.push({
      equiv: sum(t, possibly),
      phrase: one
        ? `reached ${behaviourWords(first.claim)}; ${first.possiblySays ?? `a label calls it ${one}`} (possibly, not confirmed)`
        : "reached wallets that behave like a service (an exchange or similar); a label on some of them is only a possibility",
      brief: one ? `reached a service a label calls ${one} (possibly)` : "reached wallets that behave like a service, a label on some only a possibility",
    });
  }
  if (named.length > 0) {
    const cats = (ls: number[]) => [...new Set(ls.map((i) => categoryName(t.leads[i]!.category).toLowerCase()))].join(", ");
    const say = (ls: number[], said: string) => out.push({ equiv: sum(t, ls), phrase: `reached ${said}`, brief: `reached ${said}` });
    const most = mostlyOneService(t, named);
    if (most) {
      say(most.leads, most.one);
      say(most.others, `other services a label names or the trace identified (${cats(most.others)})`);
    } else say(named, oneService(t, named) ?? `services a label names or the trace identified (${cats(named)})`);
  }
  return out.sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
}

/** An end's words for the short headline. A name keeps how it is known: "labelled", "likely" or "labelled or detected". */
export function shortWords(brief: string): string {
  return brief
    .replace(/^reached (?:an address|addresses) likely (?:one|those) of “(.+?)”, (.+) \(inferred\)$/, "likely reached $1, $2")
    .replace(
      /^reached (an address|addresses) (labelled(?: or detected as)?) “(.+?)” \((.+)\)$/,
      // Two names are each in their own quotes.
      (_, at: string, how: string, names: string, kind: string) => `reached ${at} ${how} ${names.replace("” and “", " and ")}, ${kind}`,
    );
}

/** How much of it, in words: the figure under the headline says the rest. */
function howMuch(equiv: bigint, total: bigint, about: string, paid: string, largest: boolean, money: string): string {
  if (equiv >= total) return `All of ${money}`;
  if (about === paid || equiv * 1000n >= total * 999n) return `Almost all of ${money}`;
  if (equiv * 2n > total) return `Most of ${money}`;
  return largest ? `The largest part of ${money}` : `${formatShare(equiv, total)} of ${money}`;
}

/** The answer in the person's money, or null where the trace does not start from their own
 * payment (then the Story keeps the answer in shares). `own`: said to the person whose payment
 * it is ("your 2,000 USDT", the Standard level); else "the 2,000 USDT paid". */
export function moneyAnswer(t: Trace, answer: StoryAnswer, o: { past: PastService; own: boolean }): MoneyAnswer | null {
  if (!fromOwnPayment(t, o.past) || answer.outcomes.length === 0) return null;
  const labelled = new Map(t.labelsSeen.filter((l) => l.entity).map((l) => [l.address, l.entity]));
  const total = t.shareBase;
  const { decimals, symbol } = t.seedAsset;
  const first = answer.outcomes[0]!;
  let parts = points(t, first, labelled);
  // The first point is a part of the largest bar only where no other bar is larger than that
  // part (ADR-0064: the largest group first, never a smaller one); else the bar as one.
  const second = answer.outcomes[1]?.equiv ?? 0n;
  if (parts.length > 1 && parts[0]!.equiv < second) {
    // The name that holds most of it is still said, inside the bar as one.
    const name = answerName(t, first);
    const at = name ? `, ${formatShare(sum(t, name.leads), total)} of the payment at ${(first.group === "exchange" ? oneExchange : oneService)(t, name.leads)}` : "";
    parts = [
      first.group === "exchange"
        ? { equiv: first.equiv, phrase: `${EXCHANGES}${at}`, brief: EXCHANGES_BRIEF }
        : {
            equiv: first.equiv,
            phrase: `reached services: some no label names (an exchange or similar), some a label names or the trace identified${at}`,
            brief: "reached services, some named and some not",
          },
    ];
  }
  // The labelled address most of it went through opens the answer (ADR-0141); every end follows as itself.
  const way = answer.way;
  if (way) {
    const phrase = `reached an address labelled ${labelName(way.entity)}, then went on`;
    parts = [{ equiv: way.equiv, phrase, brief: phrase }, ...parts];
  }
  const [head, ...rest] = parts;
  const others = [...rest, ...answer.outcomes.slice(1).flatMap((x) => points(t, x, labelled))]
    .filter((p) => p.equiv > 0n)
    .sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  const paid = `${paidUnits(total, decimals)} ${symbol}`;
  const whose = o.own ? `your ${paid}` : `the ${paid} paid`;
  const about = aboutUnits(head!.equiv, decimals);
  // Under the Poison rule every payment made while traced funds were held counts as fully
  // traced: each amount is an upper bound, and said as one.
  const bound = t.chain !== "bitcoin" && t.rule === "poison";
  const lead = bound
    ? head!.equiv >= total
      ? `Up to all of ${whose}`
      : `Up to ${about} of ${whose}`
    : head!.equiv >= total
      ? `All of ${whose}`
      : // All but a fee's worth: the two amounts side by side would read as money missing.
        about === paidUnits(total, decimals) || head!.equiv * 1000n >= total * 999n
        ? `Almost all of ${whose}`
        : `About ${about} of ${whose}`;
  const upTo = bound ? "up to " : "";
  const next = others.slice(0, 2).map((p) => `${upTo}${aboutUnits(p.equiv, decimals)} ${symbol} (${formatShare(p.equiv, total)}) ${p.brief}`);
  const of = o.own ? "of your payment" : "of the payment";
  const share = `${upTo}${formatShare(head!.equiv, total)}`;
  const money = o.own ? "your money" : "the money";
  const much = howMuch(head!.equiv, total, about, paidUnits(total, decimals), others.every((p) => p.equiv <= head!.equiv), money);
  return {
    short: `${bound ? `Up to ${head!.equiv >= total ? "all" : formatShare(head!.equiv, total)} of ${money}` : much} ${shortWords(head!.brief)}.`,
    // All of it, or all but a fee: the headline says so, and the amount paid is the figure.
    figure: { amount: !bound && /^(?:Almost )?[Aa]ll of /.test(lead) ? `${paid} paid` : lead, share },
    headline: `${lead} ${head!.phrase}.`,
    // What went through an address and where the trace stopped are two questions: their shares do not add up.
    line: `That is ${upTo}${formatShare(head!.equiv, total)} ${of}${next.length > 0 ? `${way ? ". Where the trace stopped:" : ";"} ${next.join(" and ")}` : ""}.`,
  };
}
