import { describe, expect, it } from "vitest";
import rates from "./errorRates.json";
import {
  ADMISSION_MORE,
  ADMISSION_SHORT,
  FACT_CHECKS,
  MEASURED,
  type MeasuredRow,
  PLAIN,
  TRIED,
  accuracyItems,
  boundScope,
  factBoundLine,
  factCheckLine,
  itemsForRule,
  rateText,
  unknownRules,
} from "./accuracy";
import { LESS_TESTED } from "./assets";
import { RULES } from "./rules";

describe("accuracy (ADR-0040)", () => {
  it("the trace form calls a chain less tested exactly where no drawn sample of its traces is checked", () => {
    const sampled = new Set(FACT_CHECKS.filter((s) => s.sampled).map((s) => s.chain));
    const chains = [...new Set(FACT_CHECKS.map((s) => s.chain))];
    expect(chains.filter((c) => !sampled.has(c)).sort()).toEqual([...LESS_TESTED].sort());
  });

  it("words every measured row, and names only rules the engine has", () => {
    for (const row of MEASURED) expect(PLAIN[row.id], `no wording for measured row ${row.id}`).toBeDefined();
    expect(unknownRules()).toEqual([]);
    expect(accuracyItems()).toHaveLength(MEASURED.length);
  });

  it("takes every count from the measurement, never from the wording", () => {
    for (const x of accuracyItems()) {
      expect(x.right).toBe(x.row.n - x.row.errors);
      expect(x.outcome).toContain(`${x.right} of ${x.row.n}`);
    }
    // The wording itself holds no counts: change the row and the sentence follows.
    for (const p of Object.values(PLAIN)) {
      expect(p.outcome(7, 11)).toContain("7 of 11");
      for (const t of [p.ask, p.cases, p.ifWrong, p.caveat]) expect(t).not.toMatch(/\d+ of \d+|%/);
    }
  });

  it("gives a percentage only where the measurement printed one, and says why not otherwise", () => {
    for (const row of MEASURED) {
      const t = rateText(row);
      if (row.rate) expect(t).toContain(`${row.rate.errors_pct}%`);
      else {
        expect(t).toMatch(/^No percentage yet/);
        expect(t).not.toMatch(/\d%/);
        expect(row.rate_text).toMatch(/^None printed/);
      }
    }
    const row: MeasuredRow = { ...MEASURED[0]!, rate: null, n: 12, withheld: { few_cases: true, few_entities: true, one_entity_share: false }, entities: { low: 1, high: 1 } };
    expect(rateText(row)).toBe(
      `No percentage yet: there are only 12 cases (it needs at least ${rates.min_cases}) and they all come from one owner (it needs at least ${rates.min_entities} independent ones). A percentage from so few would look more certain than it is.`,
    );
    const printed: MeasuredRow = { ...row, rate: { errors_pct: "2.5", low_pct: "0.4", high_pct: "12.9" } };
    expect(rateText(printed)).toBe("Wrong in 2.5% of cases (with 95% confidence, between 0.4% and 12.9%).");
  });

  it("links a rule's verdicts to the tests that measured it", () => {
    expect(itemsForRule("coinjoin").map((x) => x.row.id)).toContain("coinjoin-wasabi-1x");
    expect(itemsForRule("change").map((x) => x.row.id)).toEqual(["change-wbtc-mints", "change-wbtc-burns"]);
    expect(itemsForRule("peel")).toEqual([]);
    // Every rule a measured row names is a rule of the engine.
    for (const p of Object.values(PLAIN)) for (const r of p.rules) expect(RULES.some((x) => x.id === r)).toBe(true);
  });

  it("says a wrong fact stopped the sampling, never that failing traces were left out (ADR-0035 A.5)", () => {
    // No sentence says a trace was kept out for a wrong fact: a wrong fact stopped the sampler instead.
    for (const sentence of `${ADMISSION_SHORT} ${ADMISSION_MORE}`.split(/(?<=\.) /)) {
      expect(/wrong/i.test(sentence) && /left out|not let in|kept out/i.test(sentence), sentence).toBe(false);
    }
    expect(ADMISSION_SHORT).toContain("stopped the sampling");
    expect(ADMISSION_MORE).toContain("could not all be checked");
    expect(ADMISSION_MORE).toContain("more than 20 movements");
    // The bound is said to cover traces as they were sampled, busy starts outside it.
    expect(boundScope(230)).toContain("the 230 sampled ones");
    expect(boundScope(230)).toContain("at most 20 movements");
    // Each sampled set says how many candidates were considered, from the generated file.
    for (const s of FACT_CHECKS.filter((x) => x.sampled)) expect(factCheckLine(s)).toContain(`${s.candidates} considered`);
  });

  it("states a bound on wrong facts only for sampled sets", () => {
    expect(FACT_CHECKS.length).toBeGreaterThan(0);
    for (const s of FACT_CHECKS) {
      const b = factBoundLine(s);
      if (s.sampled) expect(b).toContain(`fewer than ${s.wrong_fact_bound_pct}%`);
      else expect(b).toBeNull();
    }
  });
});

describe("the accuracy part of a case report", () => {
  it("tells the one test of a rule that has no measured row, with its count", async () => {
    const { accuracyBlocks } = await import("./report");
    const own = (await import("../../fixtures/btc_trace_alloutputs.json")).default;
    const texts = accuracyBlocks([{ id: "t1", view: own as never }]).flatMap((b) => (b.kind === "text" ? [b.text] : []));
    expect(TRIED["label.same_wallet"]).toContain("286 of 286");
    expect(texts).toContain(TRIED["label.same_wallet"]);
  });

  it("prints the tests behind the rules the trace used, with their counts", async () => {
    const { accuracyBlocks } = await import("./report");
    const large = (await import("../../fixtures/btc_trace_large.json")).default;
    const doc = { blocks: accuracyBlocks([{ id: "t1", view: large as never }]) };
    const at = doc.blocks.findIndex((b) => b.kind === "heading" && b.text === "How accurate the method is");
    expect(at).toBeGreaterThanOrEqual(0);
    const heads = doc.blocks.slice(at).flatMap((b) => (b.kind === "heading" && b.level === 3 ? [b.text] : []));
    expect(heads.length).toBeGreaterThan(0);
    for (const h of heads) {
      const item = accuracyItems().find((x) => x.plain.ask === h)!;
      const fields = doc.blocks.slice(at).find((b) => b.kind === "fields" && b.rows.some((r) => r.value === item.outcome));
      expect(fields, h).toBeDefined();
    }
  });
});
