// The rule behind each verdict of a trace, for reports and the glossary, with its thresholds and
// what it does not establish.
//
// The rules come from the engine's own list (crates/ct-trace/src/rules.rs, written from the
// constants the code uses) through the generated rules.json; a Rust test fails when that file
// is out of date, so what is shown here is what the code does.

import type { Claim } from "../api/types";
import { nodeById } from "./graph";
import { type MEdge, type MLead, type Trace, assetKey, isAllocated, isCertain } from "./model";
import data from "./rules.json";

export interface Rule {
  /** A claim's heuristic, a family of them (`allocation` for `allocation.fifo`), or a verdict
   * without a claim of its own (`fact`, `label`, `change`, `peel`, `swap`). */
  id: string;
  name: string;
  chains: ("bitcoin" | "account")[];
  /** Section of docs/TRACING.md ("3.2"). */
  section: string;
  detects: string;
  thresholds: string[];
  limits: string;
}

export const RULES: readonly Rule[] = data.rules as Rule[];

export function ruleById(id: string): Rule | undefined {
  return RULES.find((r) => r.id === id);
}

/** The rule of a claim's heuristic: that id, else its family (`allocation.fifo` → `allocation`). */
export function ruleFor(heuristic: string): Rule | undefined {
  return ruleById(heuristic) ?? RULES.find((r) => heuristic.startsWith(`${r.id}.`));
}

function add(out: Rule[], rule: Rule | undefined) {
  if (rule && !out.some((r) => r.id === rule.id)) out.push(rule);
}

/** The rule behind a claim: its heuristic's, a label's, or an on-chain fact's. */
export function claimRule(claim: Claim): Rule | undefined {
  switch (claim.kind) {
    case "fact":
      return ruleById("fact");
    case "attribution":
      return ruleById("label");
    case "inference":
      return ruleFor(claim.heuristic);
  }
}

/** The rules a lead rests on: its claim's rule, and the allocation or swap its amount
 * rests on when it is not the claim's own. */
export function leadRules(t: Trace, lead: MLead): Rule[] {
  const out: Rule[] = [];
  add(out, claimRule(lead.claim));
  if (t.chain !== "bitcoin" && assetKey(lead.asset) !== assetKey(t.seedAsset)) add(out, ruleById("swap"));
  if (isAllocated(t, lead)) add(out, ruleById("allocation"));
  return out;
}

/** The rules a flow is drawn by: change and peel steps (Bitcoin), swaps (account chains) and
 * amounts that are allocations. `mixed`: Bitcoin, whether the transfer's funds were mixed. */
export function edgeRules(t: Trace, e: MEdge, mixed = false): Rule[] {
  const out: Rule[] = [];
  if (e.role.role === "change") add(out, ruleById("change"));
  if (e.peel) add(out, ruleById("peel"));
  if (e.role.role === "swap") add(out, ruleById("swap"));
  const allocated = t.chain === "bitcoin" ? mixed || e.mixed_in !== null : e.mixed_in !== null && !isCertain(e);
  if (allocated) add(out, ruleById("allocation"));
  return out;
}

/** Bitcoin: whether the traced funds on a transfer were mixed with other funds (its flows
 * say where). Account chains carry it on the edge. */
export function edgeMixed(t: Trace, e: MEdge): boolean {
  if (t.chain !== "bitcoin") return false;
  const to = nodeById(t, e.target)?.address ?? null;
  return t.flows.some((f) => f.txid === e.txid && f.to === to && !!f.mixed_in);
}

/** Where the method is written down. */
export function sectionText(rule: Rule): string {
  return `TRACING.md §${rule.section}`;
}

/** The rules are this build's list. A saved trace keeps the verdicts of the version that made
 * it, so where that is not the running version (`now`) a threshold printed here can have been
 * different when the trace was made: this says so. Null when the two are the same version. */
export function rulesVersionNote(made: string | null | undefined, now: string | null | undefined): string | null {
  if (made && now && made === now) return null;
  const by = made ? `by OpenChainTrail ${made}` : "by a version of OpenChainTrail that did not record its number";
  const as = now ? `as OpenChainTrail ${now} applies them` : "as the version now running applies them";
  return `This trace was made ${by}; the rules are printed ${as}. A threshold can have been different when the trace was made.`;
}
