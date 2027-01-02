import { PDFDocument } from "pdf-lib";
import { afterEach, describe, expect, it, vi } from "vitest";
import { type MLead, toTrace, traceLabels } from "./model";
import { fontFiles } from "./fonts";
import { renderHtml } from "./html";
import { renderPdf } from "./pdf";
import type { AnyTrace } from "./graph";
import type { Block } from "./report";
import { biggestWay, companies, daysWords, paymentsAt, roughUnits, splitRows, wholePercent } from "./reportAnswer";
import { SERVICE_ENDS, endingKind } from "./nextSteps";
import { paperReport } from "./reportPaper";
import { shortReport, shortRequestBlocks } from "./reportShort";
import { mainRouteLead } from "./reportSections";
import { routeSteps } from "./reportParts";
import { sharesNote } from "./story";
import { sharesCaution } from "./shortAnswer";
import { ALL_SECTIONS } from "./reportSections";

const all = Object.entries(import.meta.glob<{ default: AnyTrace }>(["../../fixtures/*trace*.json", "../../fixtures/earlier/*trace*.json"], { eager: true })).map(
  ([f, m]) => [f.replace(/^.*fixtures\//, ""), m.default] as const,
);
const of = (name: string) => all.find(([f]) => f === `${name}.json`)![1];
const when = new Date(1_764_100_000_000);
const words = (blocks: Block[]) => JSON.stringify(blocks.map((b) => (b.kind === "image" ? { ...b, png: null } : b)));
const one = <K extends Block["kind"]>(blocks: Block[], kind: K) => blocks.find((b): b is Extract<Block, { kind: K }> => b.kind === kind);

afterEach(() => vi.unstubAllGlobals());

describe("the report on one trace (ADR-0192)", () => {
  it.each(all)("opens with the answer in one sentence, a picture of it and what to do: %s", (_, view) => {
    const t = toTrace(view);
    const { blocks } = paperReport(view, {}, when);
    const lead = one(blocks, "lead")!;
    expect(blocks[0]).toBe(lead);
    expect(lead.text).toMatch(/^[A-Z\d<>].*\.$/);
    expect(lead.text.length).toBeLessThan(230);
    if (lead.bold) expect(lead.text).toContain(lead.bold);
    const split = one(blocks, "split");
    if (split) {
      // The top says the picture's largest place, as sure as the picture does.
      const most = lead.facts.find((f) => f.more.endsWith("of the money"))!;
      const row = split.rows.find((r) => r.name === most.value)!;
      expect(most.more.toLowerCase()).toBe(`${row.chip ? `${row.chip}, ` : ""}${row.share} of the money`.toLowerCase());
      expect(split.rows.length).toBeGreaterThan(0);
      expect(split.rows.length).toBeLessThanOrEqual(5);
      // The shares are of the whole, never more; the Poison rule's are upper bounds.
      if (t.chain === "bitcoin" || t.rule !== "poison") expect(split.rows.reduce((n, r) => n + r.permille, 0)).toBeLessThanOrEqual(1000);
      for (const r of split.rows) expect(r.share, r.name).not.toBe("0%");
    }
    // Every page after it is data: the first page break follows the payment.
    const end = blocks.findIndex((b) => b.kind === "pagebreak");
    expect(blocks.slice(0, end).some((b) => b.kind === "heading" && b.text.startsWith("The payment"))).toBe(true);
    for (const s of t.starts) expect(words(blocks)).toContain(s.txid);
  });

  it.each(all)("says every guess as one: %s", (_, view) => {
    const t = toTrace(view);
    const rows = splitRows(t);
    for (const c of companies(t)) {
      const claims = c.leads.map((i) => t.leads[i]!.restLabel?.claim ?? t.leads[i]!.claim);
      const low = claims.some((x) => x.kind !== "fact" && x.confidence === "low");
      if (c.sure === "recorded") continue;
      if (low) expect(c.sure, c.name).toBe("possibly");
      else if (claims.some((x) => x.kind === "inference")) expect(c.sure, c.name).toBe("likely");
      // One name, one word for how sure it is, on the page and in the list of payments.
      const row = rows.filter((r) => r.name === c.name);
      expect(row.length).toBeLessThanOrEqual(1);
      if (row[0]?.chip && !row[0].what.includes("Not followed")) expect(row[0].chip.toLowerCase(), c.name).toBe(c.sure);
    }
    const lead = one(paperReport(view, {}, when).blocks, "lead")!;
    const top = rows[0];
    if (top?.chip && lead.bold && lead.bold === top.name) expect(lead.text).toMatch({ Labelled: /labelled/, Likely: /likely/, Possibly: /possibly|unsure/ }[top.chip]);
  });

  it.each(all)("lists a company's payments as the blockchain has them: %s", (_, view) => {
    const t = toTrace(view);
    const txs = new Set([...t.flows.map((f) => f.txid), ...t.leads.flatMap((l) => l.path), ...t.starts.map((s) => s.txid)]);
    const named = new Set([...t.flows.flatMap((f) => [f.from, f.to]), ...t.leads.map((l) => l.address), ...t.graph.nodes.map((n) => n.address)]);
    for (const c of companies(t))
      for (const p of c.payments) {
        if (p.tx) expect(txs.has(p.tx), p.tx).toBe(true);
        for (const a of [p.from, p.to]) if (a) expect(named.has(a), a).toBe(true);
      }
  });

  it.each(all)("the list's payments come to what page one says the company got: %s", (_, view) => {
    const t = toTrace(view);
    for (const c of companies(t)) {
      const sum = c.payments.reduce((n, p) => n + p.equiv, 0n);
      // Never more than a thousandth apart: a part too small to follow is in the one and not in the other.
      expect(sum > c.equiv ? (sum - c.equiv) * 1000n <= c.equiv : (c.equiv - sum) * 1000n <= c.equiv, `${c.name}: ${sum} and ${c.equiv}`).toBe(true);
    }
  });

  it.each(all)("speaks in plain statements, never as somebody: %s", (_, view) => {
    const html = renderHtml(paperReport(view, {}, when)).replace(/<style>[^]*?<\/style>/, "").replace(/<[^>]+>/g, "\n");
    expect(html).not.toMatch(/\b(?:we|our|us|I|my)\b/i);
    expect(html).not.toMatch(/\bPress “/);
  });

  it("says a label of crime between the two ends in one way, and not as where the money is from", () => {
    const { blocks } = paperReport(of("btc_trace_colonial_backward"), {}, when);
    expect(one(blocks, "lead")!.facts.at(-1)).toEqual({ label: "Flagged wallet on the route", value: "Colonial Pipeline ransom 2021", more: "Ransomware, labelled", bad: true });
    expect(one(blocks, "ask")!.text).toContain("Flagged wallet on the route: “Colonial Pipeline ransom 2021” (ransomware).");
    expect(words(blocks)).not.toMatch(/[Pp]assed (?:through|an address)/);
  });

  it.each(all)("ends each detail with one full stop: %s", (_, view) => {
    expect(words(paperReport(view, {}, when).blocks).replace(/\.\.\./g, "")).not.toMatch(/\.\. |\.\."/);
  });

  it.each(all)("calls a payer the customer's own address only at a service's end, and never one with a label: %s", (_, view) => {
    const t = toTrace(view);
    const labelled = new Set(traceLabels(t).map((l) => l.address));
    t.leads.forEach((_l, i) => {
      for (const p of paymentsAt(t, [i])) {
        if (!p.deposit) continue;
        expect(SERVICE_ENDS.has(endingKind(t.leads[i]!)), t.leads[i]!.title).toBe(true);
        expect(labelled.has(p.from!), p.from!).toBe(false);
      }
    });
  });

  it("says the label of the address paid, once, as sure as it is", () => {
    for (const [name, value, more] of [["btc_trace_colonial", "DarkSide", "Ransomware, unsure"], ["eth_trace_exchange10", "Defendant property", "Hack / theft, unsure"]] as const)
      expect(one(paperReport(of(name), {}, when).blocks, "lead")!.facts[1], name).toEqual({ label: "Paid to", value, more, bad: true });
    // The wallets with a crime's label past it are still said.
    expect(one(paperReport(of("btc_trace_colonial"), {}, when).blocks, "lead")!.notes).toContain("Also on the route: Colonial Pipeline ransom 2021 (ransomware, labelled).");
    for (const [f, view] of all) {
      const t = toTrace(view);
      const label = t.starts.length === 1 && traceLabels(t).find((l) => l.address === t.starts[0]!.address);
      const said = words(paperReport(view, {}, when).blocks.slice(0, paperReport(view, {}, when).blocks.findIndex((b) => b.kind === "pagebreak"))).match(/Paid to an address labelled/g) ?? [];
      expect(said.length, f).toBe(label ? 1 : 0);
    }
  });

  it.each(all)("says where no second source was asked, in a line: %s", (_, view) => {
    expect(words(paperReport(view, {}, when).blocks).match(/Second source: not asked\./g)).toHaveLength(1);
  });

  it.each(all)("says “most” only of more than half: %s", (_, view) => {
    const { text } = one(paperReport(view, {}, when).blocks, "lead")!;
    const largest = Math.max(0, ...splitRows(toTrace(view)).map((r) => r.permille));
    if (/^Most of /.test(text)) expect(largest).toBeGreaterThanOrEqual(500);
    if (/^The largest part of /.test(text)) expect(largest).toBeLessThanOrEqual(500);
  });

  it("says what a payment was a part of, however small the rest", () => {
    const t = toTrace(of("btc_trace_colonial"));
    const ps = paymentsAt(t, t.leads.map((_l, i) => i));
    expect(ps.map((p) => [p.amount, p.whole])).toContainEqual(["63.69093287 BTC", "69.60422177 BTC"]);
    expect(words(paperReport(of("btc_trace_colonial"), {}, when).blocks)).toContain("Part of a payment of 69.60422177 BTC.");
  });

  it("lists one payment once where several ends share it", () => {
    const t = toTrace(of("btc_trace_silkroad"));
    const ends = t.leads.map((_l, i) => i);
    const ps = paymentsAt(t, ends);
    expect(ends.flatMap((i) => paymentsAt(t, [i])).length).toBeGreaterThan(ps.length);
    expect(new Set(ps.map((p) => [p.tx, p.from, p.to].join())).size).toBe(ps.length);
  });

  it("puts the address, the transaction, when and how much in the box that asks", () => {
    let boxes = 0;
    for (const [f, view] of all) {
      const { blocks } = paperReport(view, {}, when);
      const box = one(blocks, "ask");
      if (!box) continue;
      boxes += 1;
      const t = toTrace(view);
      const c = companies(t)[0]!;
      const big = [...c.payments].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0))[0]!;
      const said = box.rows.map((r) => r.value).join("\n");
      for (const x of [t.direction === "backward" ? big.from : big.to, big.tx, big.amount]) if (x) expect(said, f).toContain(x);
      if (big.time !== null) expect(said, f).toContain(" UTC");
      // The same payment is not printed again under it.
      const again = blocks.filter((b) => b.kind === "pay" && b.figure === big.amount && b.rows.some((r) => r.value === big.tx) && b.rows.some((r) => r.value === (t.direction === "backward" ? big.from : big.to)));
      expect(again.length, f).toBe(0);
    }
    expect(boxes).toBeGreaterThan(5);
  });

  it("says that the money was seized, and what the court document says, in both reports", () => {
    // The names as the built-in labels have them now: the recording has older ones.
    const view = JSON.parse(JSON.stringify(of("btc_trace_colonial")).replaceAll(/Colonial Pipeline ransom \(2021\): the FBI's \\"Subject Address\\"/g, "Colonial Pipeline ransom (2021): address it was seized at").replaceAll("addresses on the affidavit's trail", "addresses on its way")) as AnyTrace;
    const full = paperReport(view, {}, when).blocks;
    const lead = one(full, "lead")!;
    expect(lead.text).toContain("an address labelled “Colonial Pipeline ransom 2021, seized”");
    expect(lead.facts.map((f) => f.value)).toContain("Colonial Pipeline ransom 2021, seized");
    for (const blocks of [full, shortReport(view, {}, when).blocks]) {
      expect(words(blocks)).toContain("the FBI holds its private key. That is the document's claim, not a finding of this trace.");
      expect(words(blocks)).toContain("Colonial Pipeline ransom 2021, seized");
    }
    // A trace of nobody's documented case says nothing of a document.
    expect(words(paperReport(of("btc_trace_backward"), {}, when).blocks)).not.toContain("the document's claim");
  });

  it("keeps the largest examples to a few pages", async () => {
    for (const [name, most] of [["btc_trace_payout_chain", 2], ["tron_trace_hamas", 2], ["btc_trace_fanin", 3], ["btc_trace_large", 3], ["btc_trace_colonial_backward", 3]] as const) {
      const doc = await PDFDocument.load(await renderPdf(paperReport(of(name), {}, when), fontFiles()));
      expect(doc.getPageCount(), name).toBeLessThanOrEqual(most);
    }
  }, 60_000);

  it("says a Low label as unsure wherever its name is printed", () => {
    const { blocks } = paperReport(of("tron_trace_sdny"), {}, when);
    expect(one(blocks, "lead")!.chip!.text).toMatch(/, unsure\)$/);
    const strip = one(blocks, "strip")!;
    expect(strip.points.filter((p) => p.name.startsWith("Defendant property")).every((p) => p.name.endsWith("(unsure)"))).toBe(true);
    expect(blocks.some((b) => b.kind === "lines" && b.rows.some((r) => /Defendant property \(.*, unsure\)/.test(r[0]!)))).toBe(true);
  });

  it("calls a company possible where its label is a Low one", () => {
    const view = structuredClone(of("btc_trace_backward")) as unknown as { report: { leads: { claim: MLead["claim"] }[] } };
    for (const l of view.report.leads) if (l.claim.kind === "attribution") l.claim.confidence = "low";
    const { blocks } = paperReport(view as never, {}, when);
    expect(one(blocks, "lead")!.text).toMatch(/possibly came from Bitfinex/);
    expect(words(blocks)).toContain("possibly Bitfinex's, not confirmed");
  });

  it("asks a company first, and prints who asks only where the person said so", () => {
    const view = of("btc_trace_payout_chain");
    const { blocks } = paperReport(view, {}, when);
    expect(one(blocks, "next")).toEqual({ kind: "next", bold: "Ask Changelly", text: "whose accounts got the 3 payments. Send it this report." });
    expect(words(blocks)).not.toContain("Asked by");
    const about = { name: "A. Person", reference: "R-1", own_address: "", what_happened: "" };
    const filled = words(paperReport(view, { about } as never, when).blocks);
    expect(filled).toContain("A. Person");
    expect(filled).not.toContain("Asked by");
    expect(words(paperReport(view, { caseTitle: "My case" }, when).blocks)).toContain('"text":"Asked by"');
    // What lies past a possible payout chain is nobody to ask: it may be other people's money.
    expect(companies(toTrace(view)).map((c) => c.name)).toEqual(["Changelly"]);
  });

  it("asks in a list, gives the sum, and says the day and the reference at the top", () => {
    const view = of("btc_trace_payout_chain");
    const { blocks } = paperReport(view, { about: { name: "", reference: "R-17", own_address: "", what_happened: "" } } as never, when);
    expect(one(blocks, "ask")!.asks).toEqual(["Are these addresses yours?", "Please keep the records of the accounts behind these payments.", "Where did you send the money after the swap?"]);
    expect(words(blocks)).toContain("With the one above: 3 payments, 6.88934272 BTC in all.");
    const lead = one(blocks, "lead")!;
    expect([lead.report, lead.made]).toEqual(["Bitcoin trace report", "25 November 2025 · Ref. R-17"]);
    expect(lead.facts).toEqual([
      { label: "Paid", value: "8.73 BTC", more: "3 August 2017", bad: false },
      { label: "From", value: "Wannacry", more: "Ransomware, labelled", bad: true },
      { label: "Most went to", value: "Changelly", more: "Likely, 79% of the money", bad: false },
    ]);
    // Who sent money holds none of it: it is not asked to hold any.
    expect(one(paperReport(of("btc_trace_backward"), {}, when).blocks, "ask")!.asks).toEqual(["Is this address yours?", "Please keep the records of the account behind this payment."]);
  });

  it("sends nobody to ask a contract or a busy wallet no one names", () => {
    expect(companies(toTrace(of("synthetic-eth_trace_forward"))).map((c) => c.name)).toEqual(["Example Exchange"]);
    expect(one(paperReport(of("btc_trace_fanin"), {}, when).blocks, "next")!.bold).toBe("Nobody to ask yet.");
  });

  it("draws the biggest route from the payment to the end, and back to it", () => {
    const f = biggestWay(toTrace(of("btc_trace_payout_chain")))!;
    expect([f.points[0]!.kind, f.points.at(-1)!.kind]).toEqual(["start", "end"]);
    const b = biggestWay(toTrace(of("btc_trace_fanin")))!;
    expect([b.points[0]!.kind, b.points.at(-1)!.kind]).toEqual(["end", "start"]);
    expect(b.joined).toBe(true);
    for (const w of [f, b]) expect(w.moves).toHaveLength(w.points.length - 1);
  });

  it("prints a picture the person took, and none they left out", () => {
    const pic = (id: string, left_out: boolean) => ({ id, kind: "view", view: "graph", shows: "Graph", words: "", taken_at: 1, format: "png", width: 1, height: 1, bytes: 1, sha256: "", left_out, image: { bytes: new Uint8Array([1]), format: "png", width: 1, height: 1 }, original: null, problem: null });
    const { blocks } = paperReport(of("btc_trace_forward"), { pictures: [pic("a", false), pic("b", true)] } as never, when);
    expect(blocks.flatMap((b) => (b.kind === "image" && b.picture ? [b.picture.id] : []))).toEqual(["a"]);
  });

  it("says over the page, in the web page too, that it was made in the demo", () => {
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    const doc = paperReport(of("btc_trace_forward"), {}, when);
    expect(one(doc.blocks, "lead")!.report).toMatch(/^DEMO/);
    expect(doc.blocks[1]).toMatchObject({ kind: "callout", tone: "bad" });
    expect(renderHtml(doc)).toContain("not a real trace");
  });

  it("is a page or two of words, not the app's reasons", () => {
    for (const [name, v] of all) expect(words(paperReport(v, { sections: ALL_SECTIONS }, when).blocks), name).not.toMatch(/Pro-rata|peel steps|allocated/);
  });
});

describe("the PDF and \"Report to hand over\" say the same", () => {
  const next = (v: AnyTrace) => one(paperReport(v, {}, when).blocks, "next");

  it.each(all)("about whether there is anybody to ask: %s", (_, v) => {
    const nobody = words(shortRequestBlocks(toTrace(v), 3)).includes("nobody to ask yet");
    if (next(v)?.bold === "Nobody to ask yet.") expect(nobody).toBe(true);
  });

  it("names the busy wallets to ask about, and prints each address", () => {
    const v = of("tron_trace_sdny");
    expect(next(v)).toMatchObject({ bold: "No company to ask yet.", text: "The owners of the 5 busy wallets are still to be identified, usually by an official request or a court order. The trace can also go on in the app." });
    const page = words(paperReport(v, {}, when).blocks);
    const busy = new Set(toTrace(v).leads.filter((l) => l.title.startsWith("Busy wallet")).map((l) => l.address!));
    expect(busy.size).toBe(5);
    for (const a of busy) expect(page).toContain(a);
    expect(next(of("btc_trace_large"))!.text).toContain("The owner of the busy wallet is still to be identified");
    expect(next(of("synthetic-btc_trace_batches"))!.text).toContain("The owner of the wallet that pays many people is still to be identified");
    expect(next(of("btc_trace_colonial"))!.bold).toBe("Nobody to ask yet.");
  });

  it.each(all)("about the number of each step of the route: %s", (_, v) => {
    const t = toTrace(v);
    const way = biggestWay(t);
    const lead = mainRouteLead(t);
    if (!way || lead === null) return;
    const link = new Map(routeSteps(t, lead, Number.MAX_SAFE_INTEGER, true)!.steps.flatMap((s) => (s.link ? [[s.link.n, s.link] as const] : [])));
    for (const m of way.moves) if (!("gap" in m) && m.tx) expect(link.get(m.n)?.tx, `step ${m.n}`).toContain(m.tx);
  });

  it("numbers a long route's last step 15, and counts the steps its picture leaves out", () => {
    const { blocks } = paperReport(of("btc_trace_large"), {}, when);
    const steps = blocks.flatMap((b) => (b.kind === "pay" && b.title.startsWith("Step ") ? [b] : []));
    const last = steps[steps.length - 1]!;
    expect(last.title).toMatch(/^Step 15: /);
    expect(JSON.stringify(last)).toContain("f52fc0e5");
    expect(steps.map((s) => Number(/\d+/.exec(s.title)![0]))).toEqual([1, 2, 3, 4, 5, 6, 10, 11, 12, 13, 14, 15]);
    expect(one(blocks, "strip")!.links.map((l) => l.over)).toContain("13 more steps");
  });
});

describe("what the PDF says of its amounts", () => {
  it("the whole of a payment that is off by two cents", () => {
    const page = words(paperReport(of("tron_trace_hamas"), {}, when).blocks);
    expect(page).toContain("23,605.965105 USDT");
    expect(page).toContain("Part of a payment of 23,605.985034 USDT.");
  });

  it.each(all)("estimates only where the screen says so: %s", (_, v) => {
    const said = sharesCaution(sharesNote(toTrace(v)));
    if (said === null) expect(words(paperReport(v, {}, when).blocks)).not.toMatch(/Amounts are estimates|the most it can be/);
  });

  it("no estimates where nearly everything is certain", () => {
    expect(words(paperReport(of("btc_trace_colonial"), {}, when).blocks)).not.toContain("estimates");
    expect(words(paperReport(of("btc_trace_forward"), {}, when).blocks)).toContain("Amounts are estimates.");
  });
});

describe("amounts and days in a picture's words", () => {
  it("are short, and never nothing of something", () => {
    expect(roughUnits(6_889_500_000n, 8)).toBe("68.9");
    expect(roughUnits(4_343_609_498_672n, 8)).toBe("43,436");
    expect(roughUnits(8_834n, 8)).toBe("0.000088");
    expect(roughUnits(872_757n, 8, true)).toBe("0.009");
    expect(wholePercent(1n, 1000n)).toBe("<1%");
    expect(wholePercent(999n, 1000n)).toBe(">99%");
    expect(wholePercent(1000n, 1000n)).toBe("100%");
    const day = (s: string) => Date.parse(`${s}T12:00:00Z`) / 1000;
    expect(daysWords([day("2026-11-25"), day("2026-11-26")])).toBe("25 to 26 November 2026");
    expect(daysWords([day("2021-03-24"), day("2021-05-08")])).toBe("24 March to 8 May 2021");
    expect(daysWords([day("2021-03-24"), null])).toBe("24 March 2021");
  });
});

describe("a company past a busy wallet that was paid", () => {
  const eth = of("synthetic-tron_trace_forward") as AnyTrace & { report: { seed_to: { value: string } } };
  const claim = { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: ["address has 2002 transactions (busy wallet)"] };
  const busy = { ...eth, busy_start: { address: eth.report.seed_to.value, tx_count: 2002, token_transfer_count: 1874, claim } } as unknown as AnyTrace;
  const { blocks } = paperReport(busy, {}, when);

  it("is asked under a heading of its own, not under the wallets still to identify", () => {
    const at = blocks.findIndex((b) => b.kind === "ask");
    expect(at).toBeGreaterThan(0);
    const over = blocks.slice(0, at).filter((b) => b.kind === "heading").at(-1);
    expect(over).toMatchObject({ text: "Who to ask" });
    expect(blocks.some((b) => b.kind === "heading" && b.text === "Still to identify")).toBe(true);
  });
  it("says as many payments are below the box as are printed there", () => {
    // Fourteen more ends at the exchange, more than a report prints.
    const leads = (eth.report as unknown as { leads: { address: { value: string }; kind: { kind: string } }[] }).leads;
    const end = leads.find((l) => l.kind.kind === "endpoint")!;
    const many = { ...eth, report: { ...eth.report, leads: [...leads, ...Array.from({ length: 14 }, (_, i) => ({ ...end, address: { ...end.address, value: `T${"x".repeat(31)}${10 + i}` } }))] } } as unknown as AnyTrace;
    const list = paperReport(many, {}, when).blocks;
    const at = list.findIndex((b) => b.kind === "ask");
    const said = Number(/(\d+) other payments are below\./.exec(JSON.stringify(list[at]))![1]);
    const after = list.slice(at + 2);
    const printed = after.slice(0, after.findIndex((b) => b.kind !== "pay" && !(b.kind === "text" && b.style === "small"))).filter((b) => b.kind === "pay");
    expect(printed).toHaveLength(said);
    expect(JSON.stringify(after)).toMatch(/\d+ smaller payments? (?:is|are) /);
  });
  it("leaves no number out of the payments", () => {
    for (const [, v] of [["busy", busy] as const, ...all]) {
      const numbers = paperReport(v, {}, when).blocks.flatMap((b) => (b.kind === "pay" && b.n ? [Number(b.n)] : []));
      expect(numbers).toEqual(numbers.map((_, i) => i + 1));
    }
  });
});
