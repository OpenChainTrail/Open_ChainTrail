import { describe, expect, it } from "vitest";
import type { CaseAbout, CaseFile, TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial.json";
import { type Trace, toTrace } from "./model";
import { fontFiles } from "./fonts";
import { renderHtml } from "./html";
import { renderPdfCounted } from "./pdf";
import { type Block, caseReport, traceReport } from "./report";
import { paperReport } from "./reportPaper";
import { PAYMENT_HEADING } from "./reportPayment";
import { ABOUT_GUIDE, EMPTY_ABOUT, aboutBlocks, aboutEmpty, sameAbout, sessionAbout, setSessionAbout, aboutStart, carriedOver, savedCopies, aboutAsked, aboutGiven, aboutSkipped, asksAboutFirst, handoverAbout, carryAbout, forgetAboutState, noteSavedTo, aboutPayment, ownAddressNote, addNotesText, senderOffer, rememberPerson, savedAbout, savedAboutStart, traceAboutBlocks } from "./reportAbout";
import { SHORT_FITS, SHORT_PAGES, shortReport } from "./reportShort";
import { summarySheet } from "./workbook";

const when = new Date(Date.UTC(2026, 0, 1));
const view = colonial as unknown as TraceView;
const about: CaseAbout = {
  name: "A. Person",
  reference: "CR-2026-0042",
  own_address: "bc1qexampleownaddress",
  what_happened: "I sent the coins to a site that said it was an exchange. It stopped answering.",
};

function file(a?: CaseAbout): CaseFile {
  return {
    format: "chaintrail-case",
    version: a ? 3 : 2,
    id: "2026-12-19-abc123",
    title: "Case",
    notes: "",
    created_at: 0,
    updated_at: 0,
    next_trace: 1,
    traces: [],
    annotations: [],
    next_finding: 1,
    findings: [],
    next_bookmark: 1,
    bookmarks: [],
    ...(a ? { about: a } : {}),
  };
}

const headingAt = (blocks: Block[]) => blocks.findIndex((b) => b.kind === "heading" && b.text === "About this report");

describe("details for a report's first page (ADR-0068)", () => {
  it("are said as the person's own words, only the fields given", () => {
    expect(aboutBlocks(null)).toEqual([]);
    expect(aboutBlocks({ ...EMPTY_ABOUT, name: "  " })).toEqual([]);
    const blocks = aboutBlocks({ ...about, reference: "" });
    expect(blocks[0]).toEqual({ kind: "heading", level: 2, text: "About this report" });
    expect(blocks[1]).toEqual({
      kind: "fields",
      rows: [
        { label: "Victim or complainant", value: "A. Person" },
        { label: "Own address (paid from)", value: "bc1qexampleownaddress", mono: true },
      ],
    });
    expect(blocks[2]).toMatchObject({ kind: "note", text: about.what_happened });
    expect(blocks.at(-1)).toEqual({ kind: "text", style: "small", text: ABOUT_GUIDE });
    expect(ABOUT_GUIDE).toContain("come from the person who made this report");
  });

  it("come right after the cover and the payment of the full, short and case reports, and nowhere without them", () => {
    for (const blocks of [traceReport(view, { about }, when).blocks, shortReport(view, { about }, when).blocks]) {
      expect(blocks[0]!.kind).toBe("cover");
      // Cover (and in the short report what it is), the payment's heading and its fields, then these.
      const payment = blocks.findIndex((b) => b.kind === "heading" && b.text === PAYMENT_HEADING);
      expect([1, 2]).toContain(payment);
      expect(headingAt(blocks)).toBe(payment + 2);
    }
    const c = caseReport(file(about), [], when).blocks;
    expect(c[0]!.kind).toBe("cover");
    expect(headingAt(c)).toBe(1);
    expect(headingAt(traceReport(view, {}, when).blocks)).toBe(-1);
    expect(headingAt(shortReport(view, {}, when).blocks)).toBe(-1);
    expect(headingAt(caseReport(file(), [], when).blocks)).toBe(-1);
  });

  it("are printed by every writer: PDF, HTML and Excel", async () => {
    const doc = paperReport(view, { about }, when);
    expect(renderHtml(doc)).toContain("CR-2026-0042");
    // The Excel report sheet keeps only the answer and key figures (ADR-0067), and these details.
    const sheet = JSON.stringify(summarySheet(doc).rows);
    expect(sheet).toContain("bc1qexampleownaddress");
    expect(sheet).toContain(about.what_happened);
    const pdf = await renderPdfCounted(doc, fontFiles());
    expect(pdf.pages).toBeGreaterThan(0);
  }, 60_000);

  it("leave the short report on two pages", async () => {
    let pages = Infinity;
    for (const fit of SHORT_FITS) {
      pages = (await renderPdfCounted(shortReport(view, { about }, when, fit), fontFiles())).pages;
      if (pages <= SHORT_PAGES) break;
    }
    expect(pages).toBeLessThanOrEqual(SHORT_PAGES);
  }, 60_000);

  it("outside a case are kept in this window only, trimmed, and with their own trace", () => {
    forgetAboutState();
    expect(aboutEmpty(sessionAbout("tron"))).toBe(true);
    setSessionAbout("tron", { ...about, name: "  A. Person  " });
    expect(sessionAbout("tron").name).toBe("A. Person");
    expect(sameAbout(sessionAbout("tron"), about)).toBe(true);
    expect(sameAbout(undefined, EMPTY_ABOUT)).toBe(true);
    // Another trace's report prints none of them: the address and the account are about one
    // payment. Its form opens with the name and the reference only, to keep or change.
    expect(aboutEmpty(sessionAbout("bitcoin"))).toBe(true);
    expect(aboutStart("bitcoin")).toEqual({ name: "A. Person", reference: about.reference, own_address: "", what_happened: "" });
    expect(sameAbout(aboutStart("tron"), about)).toBe(true);
    forgetAboutState();
    expect(aboutStart("bitcoin")).toEqual(EMPTY_ABOUT);
  });
});

describe("asking for the details before the handover report, and carrying them into a case", () => {
  const given = { name: "A. Person", reference: "CR-1", own_address: "", what_happened: "" };

  it("asks the first time for a trace, never again once kept or skipped, and never when some are given", () => {
    forgetAboutState();
    expect(asksAboutFirst("trace-1", null)).toBe(true);
    expect(asksAboutFirst("trace-1", EMPTY_ABOUT)).toBe(true);
    expect(asksAboutFirst("trace-1", given)).toBe(false);
    aboutAsked("trace-1");
    expect(asksAboutFirst("trace-1", null)).toBe(false);
    // Another trace is asked for on its own.
    expect(asksAboutFirst("trace-2", null)).toBe(true);
  });

  it("leaves out the case's own name and reference too where the report was asked for without them", () => {
    forgetAboutState();
    const ofCase = { ...EMPTY_ABOUT, name: "The case's own", reference: "REF-1" };
    expect(handoverAbout("trace-1", ofCase)).toBe(ofCase);
    aboutSkipped("trace-1");
    expect(handoverAbout("trace-1", ofCase)).toBeNull();
    expect(handoverAbout("trace-2", ofCase)).toBe(ofCase);
    // What happened was said since, on the case's page or in the form: printed, with the rest.
    expect(handoverAbout("trace-1", about)).toBe(about);
    aboutGiven("trace-1");
    expect(handoverAbout("trace-1", ofCase)).toBe(ofCase);
  });

  it("puts details typed outside a case into the copies this window saved, never over what a case says", async () => {
    forgetAboutState();
    const NEW = { traces: [{ id: "T1" }] };
    const files: Record<string, CopyFile> = {
      a: { id: "a", ...NEW },
      b: { id: "b", about: { ...EMPTY_ABOUT, name: "The case's own" }, traces: [{ id: "T1", about: { own_address: "", what_happened: "Said in the case" } }] },
      // The case holds another payment too: the name is the case's already, the account is not.
      c: { id: "c", about: { ...EMPTY_ABOUT, name: "The case's own" }, traces: [{ id: "T1", about: { own_address: "other", what_happened: "Another payment" } }, { id: "T2" }] },
    };
    const updates: string[] = [];
    const io = {
      get: async (id: string) => {
        if (!files[id]) throw new Error("not found");
        return files[id]!;
      },
      update: async (id: string, trace: string, a: CaseAbout) => {
        updates.push(`${id}/${trace}`);
        const f = files[id]!;
        return (files[id] = {
          ...f,
          about: { ...EMPTY_ABOUT, name: a.name, reference: a.reference },
          traces: f.traces.map((t) => (t.id === trace ? { ...t, about: { own_address: a.own_address, what_happened: a.what_happened } } : t)),
        });
      },
    };
    for (const [id, trace] of [["a", "T1"], ["b", "T1"], ["c", "T2"], ["gone", "T1"]] as const) noteSavedTo(id, "trace-1", trace);
    // Only the copies of that trace.
    noteSavedTo("d", "trace-2", "T1");
    expect(savedCopies("trace-2")).toEqual([{ id: "d", trace: "T1" }]);
    await carryAbout({ ...given, name: "  A. Person " }, io, savedCopies("trace-1"));
    expect(savedAbout(files.a!, "T1")).toEqual({ ...given, name: "A. Person" });
    // What the case and its trace say stays; a reference it lacks is filled in.
    expect(savedAbout(files.b!, "T1")).toEqual({ name: "The case's own", reference: given.reference, own_address: "", what_happened: "Said in the case" });
    expect(savedAbout(files.c!, "T2")).toEqual({ ...given, name: "The case's own" });
    expect(savedAbout(files.c!, "T1")).toMatchObject({ own_address: "other", what_happened: "Another payment" });
    // Empty details change nothing.
    updates.length = 0;
    expect(await carryAbout(EMPTY_ABOUT, io, [{ id: "a", trace: "T1" }])).toEqual([]);
    expect(updates).toEqual([]);
  });
});

type CopyFile = Pick<CaseFile, "about"> & { id: string; traces: Pick<CaseFile["traces"][number], "id" | "about">[] };

describe("two payments in one case", () => {
  const two: CopyFile = {
    id: "x",
    about: { ...about, own_address: "", what_happened: "" },
    traces: [{ id: "T1", about: { own_address: about.own_address, what_happened: about.what_happened } }, { id: "T2" }],
  };

  it("never print one payment's address and account in the other's report", () => {
    expect(savedAbout(two, "T1")).toEqual(about);
    const other = savedAbout(two, "T2");
    expect(other).toEqual({ name: about.name, reference: about.reference, own_address: "", what_happened: "" });
    expect(aboutPayment(other)).toBe(false);
    for (const blocks of [paperReport(view, { about: other }, when).blocks, shortReport(view, { about: other }, when).blocks]) {
      expect(JSON.stringify(blocks)).not.toContain(about.own_address);
      expect(JSON.stringify(blocks)).not.toContain(about.what_happened);
    }
    // Nor does the other's form offer them.
    expect(savedAboutStart(two, "T2")).toEqual(other);
  });

  it("what a case held for all its traces is offered where it can only be about one, printed by none", () => {
    const older = { about, traces: [{ id: "T1" }] };
    expect(aboutPayment(savedAbout(older, "T1"))).toBe(false);
    expect(savedAboutStart(older, "T1")).toEqual(about);
    expect(aboutPayment(savedAboutStart({ about, traces: [{ id: "T1" }, { id: "T2" }] }, "T2"))).toBe(false);
  });

  it("carries the name and the reference to the next trace's form, never what belongs to one payment", () => {
    forgetAboutState();
    // Kept for a trace in a case; then a trace of another case, and one outside any case.
    rememberPerson({ name: " A. Person ", reference: "R-1", own_address: "bc1qown", what_happened: "Sent it." });
    const next = { name: "A. Person", reference: "R-1", own_address: "", what_happened: "" };
    expect(savedAboutStart({ about: undefined, traces: [{ id: "T1" }] }, "T1")).toEqual(next);
    expect(aboutStart("another")).toEqual(next);
    // What a case says itself stands, and no report prints what was only offered.
    expect(savedAboutStart({ about: { ...EMPTY_ABOUT, name: "B" }, traces: [{ id: "T1" }, { id: "T2" }] }, "T1")).toEqual({ ...EMPTY_ABOUT, name: "B" });
    expect(savedAbout({ about: undefined, traces: [{ id: "T1" }] }, "T1")).toEqual(EMPTY_ABOUT);
    forgetAboutState();
  });

  it("a case report prints each payment's own under its answer", () => {
    expect(traceAboutBlocks(undefined)).toEqual([]);
    const blocks = traceAboutBlocks(two.traces[0]!.about);
    expect(blocks).toEqual([
      { kind: "fields", rows: [{ label: "Own address (paid from)", value: about.own_address, mono: true }] },
      expect.objectContaining({ kind: "note", text: about.what_happened }),
    ]);
  });

  it("an own address of another chain is noticed, by its shape", () => {
    const evm = "0x52908400098527886E0F7030069857D2E4169EE7";
    const tron = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
    const btc = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    expect(ownAddressNote("", "tron")).toBeNull();
    expect(ownAddressNote(tron, "tron")).toBeNull();
    expect(ownAddressNote(evm, "arbitrum")).toBeNull();
    expect(ownAddressNote(btc, "bitcoin")).toBeNull();
    expect(ownAddressNote(btc, "tron")).toContain("a Bitcoin address, but the payment traced here was made on Tron");
    expect(ownAddressNote(tron, "ethereum")).toContain("a Tron address");
    expect(ownAddressNote(evm, "bitcoin")).toContain("an Ethereum address");
    expect(ownAddressNote("my wallet", "ethereum")).toContain("does not read as");
  });
});

describe("a second report's form", () => {
  it("knows a name taken over from the last report from one given for this trace", () => {
    expect(carriedOver({ ...EMPTY_ABOUT, name: "A. Person" }, null)).toBe(true);
    expect(carriedOver({ ...EMPTY_ABOUT, reference: "CR-1" }, EMPTY_ABOUT)).toBe(true);
    expect(carriedOver(about, about)).toBe(false);
    expect(carriedOver(EMPTY_ABOUT, null)).toBe(false);
    expect(carriedOver({ ...EMPTY_ABOUT, what_happened: "x" }, null)).toBe(false);
  });
});

describe("the sender offered as the person's own address", () => {
  const t = toTrace(colonial as unknown as TraceView);
  const paid = (addresses: string[], count = addresses.length): Trace => ({
    ...t,
    startLabels: [],
    starts: [{ ...t.starts[0]!, payers: { tx: t.starts[0]!.txid, addresses, count, unnamed_inputs: 0, newly_mined: false } }],
  });
  it("is asked only where one address paid, and no label names it", () => {
    expect(senderOffer(paid(["bc1qown"]))).toBe("bc1qown");
    // Several addresses paid together: which one is not picked from them.
    expect(senderOffer(paid(["bc1qown", "bc1qtwo"]))).toBeNull();
    const labelled = { ...paid(["bc1qown"]), startLabels: [{ address: "bc1qown" } as Trace["startLabels"][number]] };
    expect(senderOffer(labelled)).toBeNull();
    // A label of the sender's, kept apart from the start's: the swap service that paid is not "you".
    const p = paid(["bc1qown"]);
    const notes = { ...p.source.view.label_notes, senders: [{ address: { chain: "bitcoin", value: "bc1qown" }, entity: "A swap service" }] };
    const byService = { ...p, source: { ...p.source, view: { ...p.source.view, label_notes: notes } } } as unknown as Trace;
    expect(senderOffer(byService)).toBeNull();
    expect(senderOffer({ ...paid(["bc1qown"]), direction: "backward" })).toBeNull();
  });
  it("counts the person's notes in the choice to print them", () => {
    expect(addNotesText(1)).toBe("You wrote 1 note: print it in the report");
    expect(addNotesText(3)).toBe("You wrote 3 notes: print them in the report");
  });
});
