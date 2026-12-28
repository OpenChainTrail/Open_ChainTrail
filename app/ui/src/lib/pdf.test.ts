import { describe, expect, it } from "vitest";
import { fontFiles } from "./fonts";
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFRawStream, PDFString, decodePDFRawStream } from "pdf-lib";
import type { AccountTraceView, TraceView } from "../api/types";
import bridge from "../../fixtures/eth_trace_bridge.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { renderPdfCounted } from "./pdf";
import { outline } from "./pdfTags";
import { type Block, traceReport } from "./report";
import { graphPicture } from "./reportGraph";

/** A page's drawing instructions, as text. */
const pageText = (doc: PDFDocument, at: number): string => {
  const c = doc.getPage(at).node.Contents();
  const streams = c instanceof PDFArray ? c.asArray().map((r) => doc.context.lookup(r)) : [c];
  return streams.map((x) => (x instanceof PDFRawStream ? new TextDecoder("latin1").decode(decodePDFRawStream(x).decode()) : "")).join("\n");
};

describe("the escaped-character note", () => {
  it("counts the characters drawn as code points, once each where drawn", async () => {
    // U+E000 is a private-use character no bundled font has.
    const odd = "\u{E000}";
    const doc = {
      title: "Test",
      footer: "Test",
      generatedAt: new Date(Date.UTC(2026, 0, 1)),
      appVersion: null,
      blocks: [
        { kind: "text" as const, text: `one ${odd} here` },
        { kind: "text" as const, text: `one ${odd} here` },
        // One unbroken run, longer than a line: wrapped by measuring growing prefixes.
        { kind: "text" as const, text: odd.repeat(200) },
      ],
    };
    const { escaped } = await renderPdfCounted(doc, fontFiles());
    expect(escaped).toBe(202);
  }, 30_000);
});

describe("pictures, pages on their side and the contents list (ADR-0058)", () => {
  const when = new Date(Date.UTC(2026, 0, 1));
  const load = async (blocks: Block[]) => {
    const { bytes } = await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles());
    return PDFDocument.load(bytes);
  };
  const upright = (p: { getSize(): { width: number; height: number } }) => p.getSize().height > p.getSize().width;

  it("keeps a small graph in the text and gives a wide one a page on its side, where the text turns the page", async () => {
    const wide = traceReport(sdny as unknown as AccountTraceView, {}, when).blocks.find((b) => b.kind === "graph")!;
    if (wide.kind !== "graph") throw new Error("no graph");
    // A picture narrow enough to read on an upright page.
    const small: Block = { ...wide, picture: { ...wide.picture, width: 600, height: 300, points: wide.picture.points.slice(0, 1), lines: [] } };
    const text: Block = { kind: "text", text: "A line of the report." };
    const inline = await load([small, text]);
    expect(inline.getPages().map(upright)).toEqual([true]);
    // The wide graph waits: the text after it goes on on the first page, the graph follows on
    // its own page, and what comes after a page break is upright again.
    const turned = await load([text, wide, text, { kind: "pagebreak" }, text]);
    expect(turned.getPages().map(upright)).toEqual([true, false, true]);
    // The last thing in a report, it still gets its page.
    expect((await load([text, wide])).getPages().map(upright)).toEqual([true, false]);
  }, 30_000);

  it("keeps the amounts on the largest demo trace's page: a longer caption under it cost 22 points theirs", async () => {
    const graph = traceReport(fanin as unknown as TraceView, {}, when).blocks.find((b) => b.kind === "graph")!;
    const doc = await load([graph]);
    const alts = doc.context.enumerateIndirectObjects().flatMap(([, o]) => {
      const alt = o instanceof PDFDict ? o.get(PDFName.of("Alt")) : undefined;
      return alt instanceof PDFHexString || alt instanceof PDFString ? [alt.decodeText()] : [];
    });
    const said = alts.find((a) => a.includes("points drawn one by one"))!;
    const left = Number(/the words of (\d+) smaller point/.exec(said)?.[1] ?? 0);
    expect(left).toBeLessThanOrEqual(5);
  }, 30_000);

  it("never puts a page on its side between two rows of a table", async () => {
    const wide = traceReport(sdny as unknown as AccountTraceView, {}, when).blocks.find((b) => b.kind === "graph")!;
    const table: Block = { kind: "table", columns: [{ title: "A", width: 1 }, { title: "B", width: 1 }], rows: Array.from({ length: 80 }, (_, i) => [i % 40 === 0 ? `Service ${i}` : "", `row ${i}`]) };
    const pages = (await load([wide, table, { kind: "pagebreak" }, { kind: "text", text: "After." }])).getPages().map(upright);
    // The table is whole on upright pages; the graph follows it.
    expect(pages.indexOf(false)).toBeGreaterThan(1);
    expect(pages.filter((p) => !p)).toHaveLength(1);
  }, 30_000);

  /** Text that fills more than half a page. */
  const half: Block = { kind: "text", text: Array.from({ length: 400 }, (_, i) => `word${i}`).join(" ") };

  it("prints the page each part starts on", async () => {
    const blocks: Block[] = [
      { kind: "cover", title: "Case report", subtitle: "Test", meta: [{ label: "Made", value: "today" }] },
      { kind: "contents", items: [0, 1, 2].map((ordinal) => ({ text: `Part ${ordinal}`, level: 1 as const, ordinal })) },
      { kind: "heading", level: 1, text: "Part 0" },
      half,
      { kind: "pagebreak" },
      { kind: "heading", level: 1, text: "Part 1" },
      half,
      { kind: "pagebreak" },
      { kind: "pagebreak" },
      { kind: "heading", level: 1, text: "Part 2" },
    ];
    const made = await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles());
    expect((await PDFDocument.load(made.bytes)).getPageCount()).toBe(3);
    // The list is written from a first layout of the whole report: the pages it names are
    // the pages the parts are on in the file made.
    expect(made.headingPages).toEqual([1, 2, 3]);
  }, 30_000);

  it("leaves no page less than a third full at a break (ADR-0089)", async () => {
    const short: Block = { kind: "text", text: "A note of one line." };
    const heading = (text: string): Block => ({ kind: "heading", level: 1, text });
    // A short part goes on with the next part below it; a long one keeps its break.
    const made = await renderPdfCounted(
      {
        title: "Test",
        footer: "Test",
        generatedAt: when,
        appVersion: null,
        blocks: [heading("Part 0"), half, { kind: "pagebreak" }, heading("Notes"), short, { kind: "pagebreak" }, heading("Method"), half],
      },
      fontFiles(),
    );
    expect(made.headingPages).toEqual([1, 2, 2]);
  }, 30_000);
});

describe("share bars", () => {
  const when = new Date(Date.UTC(2026, 0, 1));
  /** How many rectangles each page draws. */
  const rects = async (blocks: Block[]) => {
    const { bytes } = await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles());
    const doc = await PDFDocument.load(bytes);
    return doc.getPages().map((p) => {
      const c = p.node.Contents();
      const streams = c instanceof PDFArray ? c.asArray().map((r) => doc.context.lookup(r)) : [c];
      const text = streams.map((x) => (x instanceof PDFRawStream ? new TextDecoder("latin1").decode(decodePDFRawStream(x).decode()) : "")).join("\n");
      // pdf-lib draws a rectangle as a path that is then filled.
      return (text.match(/^[fB]\*?$/gm) ?? []).length;
    });
  };
  const line: Block = { kind: "text", text: "A line of text that fills the page down to where the bars begin." };
  const bars: Block = {
    kind: "bars",
    rows: [
      { label: "Stopped at a labelled address", share: "84.92%", permille: 849, detail: "Named in a forfeiture case" },
      { label: "Not followed to its end", share: "15.00%", permille: 150, detail: "Not followed: hop limit reached" },
      { label: "Fees and small branches", share: "0.08%", permille: 1, detail: "not followed further" },
    ],
  };

  it("never leaves the strip at the foot of a page with its rows over the leaf", async () => {
    let split = 0;
    for (let n = 20; n <= 70; n++) {
      const lines = Array.from({ length: n }, () => line);
      // The same pages without the bars: what a page draws more than that is the bars' own.
      const without = await rects([...lines, { kind: "pagebreak" }, line]);
      const pages = await rects([...lines, bars]);
      const drawn = pages.filter((r, k) => r > (without[k] ?? without[without.length - 1]!));
      expect(drawn, `after ${n} lines`).toHaveLength(1);
      if (pages.length > 1) split++;
    }
    // The run does reach the foot of a page, or the check would show nothing.
    expect(split).toBeGreaterThan(0);
  }, 120_000);

  it.each([1, 2])("stay with the answer's sentence above them and the words under them, never either alone on a page: %i small lines", async (many) => {
    const answer: Block = { kind: "callout", tone: "info", text: "84.92% stopped at a labelled address." };
    const caption: Block = { kind: "text", style: "small", text: "Shares of the traced amount." };
    const captions = Array.from({ length: many }, () => caption);
    const after: Block = { kind: "heading", level: 2, text: "What comes next" };
    const page = async (blocks: Block[]) => (await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles())).headingPages;
    /** How many pieces of text the first page draws. */
    const wordsOnFirst = async (blocks: Block[]) => {
      const { bytes } = await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles());
      return (pageText(await PDFDocument.load(bytes), 0).match(/T[jJ]$/gm) ?? []).length;
    };
    let all: number | undefined;
    let moved = 0;
    for (let n = 30; n <= 52; n++) {
      const lines = Array.from({ length: n }, () => line);
      const pages = await rects([...lines, answer, bars, ...captions]);
      const without = await rects([...lines, { kind: "pagebreak" }, line]);
      const drawn = pages.filter((r, k) => r > (without[k] ?? without[without.length - 1]!));
      // The sentence's tint and the bars are drawn on one page.
      expect(drawn, `after ${n} lines`).toHaveLength(1);
      if (pages[0] === 1) moved++;
      else {
        // The caption did not go over alone: only the closing line for a screen reader may.
        const words = (await wordsOnFirst([...lines, answer, bars, ...captions])) - n;
        all ??= words;
        expect(all - words, `after ${n} lines`).toBeLessThanOrEqual(pages.length - 1);
      }
    }
    expect(moved).toBeGreaterThan(0);
    // A heading over them goes with them.
    expect(await page([after, ...Array.from({ length: 44 }, () => line), after, answer, bars, ...captions, after])).toEqual([1, 2, 2]);
  }, 120_000);
});

describe("tags for a screen reader", () => {
  const when = new Date(Date.UTC(2026, 0, 1));
  const render = (blocks: Block[]) => renderPdfCounted({ title: "Test", footer: "Foot", generatedAt: when, appVersion: null, blocks }, fontFiles());
  const smallGraph = () => {
    const wide = traceReport(sdny as unknown as AccountTraceView, {}, when).blocks.find((b) => b.kind === "graph")!;
    if (wide.kind !== "graph") throw new Error("no graph");
    return { ...wide.picture, width: 600, height: 300, points: wide.picture.points.slice(0, 1), lines: [] };
  };

  it("gives headings, lists and tables their place in reading order", async () => {
    const made = await render([
      { kind: "cover", title: "A report", subtitle: "About a trace", meta: [{ label: "Chain", value: "Bitcoin" }] },
      { kind: "heading", level: 1, text: "A part" },
      { kind: "text", text: "Some words that say something." },
      { kind: "heading", level: 2, text: "A smaller part" },
      { kind: "list", items: ["one", "two"] },
      { kind: "table", columns: [{ title: "Name", width: 1 }, { title: "Amount", width: 1, right: true }], rows: [["a", "1"], ["b", "2"]] },
      { kind: "fields", rows: [{ label: "Rule", value: "pro rata" }] },
    ]);
    // The last paragraph is the closing note; the running head and the footer are no part of it.
    expect(outline(made.tags)).toBe(
      "Document(Div(P H1 P P) H2 P H3 L(LI(LBody) LI(LBody)) Table(TR(TH TH) TR(TD TD) TR(TD TD)) Div(P P) P)",
    );
    const doc = await PDFDocument.load(made.bytes);
    const tree = doc.catalog.lookup(PDFName.of("StructTreeRoot"), PDFDict);
    expect(String(doc.catalog.lookup(PDFName.of("MarkInfo"), PDFDict).get(PDFName.of("Marked")))).toBe("true");
    // Every piece of marked content on a page leads back to its tag.
    const parents = tree.lookup(PDFName.of("ParentTree"), PDFDict).lookup(PDFName.of("Nums"), PDFArray);
    expect(parents.size()).toBe(doc.getPageCount() * 2);
    const page = doc.getPage(0);
    expect(String(page.node.get(PDFName.of("StructParents")))).toBe("0");
    const content = pageText(doc, 0);
    const marked = [...content.matchAll(/\/MCID (\d+)/g)].map((m) => Number(m[1]));
    expect(marked).toEqual(marked.map((_, i) => i));
    expect(parents.lookup(1, PDFArray).size()).toBe(marked.length);
    // What is not content is an artifact: nothing is drawn outside both.
    expect(content).toContain("/Artifact BMC");
    expect(content.split("BMC").length + content.split("BDC").length - 2).toBe(content.split("EMC").length - 1);
  });

  it("says a table's header once, however many pages the table takes", async () => {
    const rows = Array.from({ length: 120 }, (_, i) => [`row ${i}`, String(i)]);
    const made = await render([{ kind: "table", columns: [{ title: "Name", width: 1 }, { title: "Amount", width: 1 }], rows }]);
    expect(made.pages).toBeGreaterThan(1);
    expect(outline(made.tags).match(/TH/g)).toHaveLength(2);
    expect(outline(made.tags).match(/TR/g)).toHaveLength(121);
  });

  it("prints a column marked so under its row, across the page, in the row's own tags", async () => {
    const long = "Likely change returned to the sender (inferred, high confidence); the same address is also an end of this trace: two findings about one address, by different rules.";
    const rows = Array.from({ length: 30 }, (_, i) => [`row ${i}`, String(i), long]);
    const columns = (under: boolean) => [{ title: "Name", width: 0.43 }, { title: "Amount", width: 0.43 }, { title: "What", width: 0.14, under }];
    const made = await render([{ kind: "table", columns: columns(true), rows }]);
    expect(outline(made.tags).match(/TH/g)).toHaveLength(2);
    expect(outline(made.tags).match(/TR/g)).toHaveLength(31);
    const narrow = await render([{ kind: "table", columns: columns(false), rows }]);
    expect(made.pages * 2).toBeLessThanOrEqual(narrow.pages);
  });

  it("cuts an id into even lines, and a number in two never", async () => {
    const columns = [{ title: "Name", width: 0.7, mono: true }, { title: "Amount", width: 0.3 }];
    const lines = async (rows: string[][], cols: { title: string; width: number; mono?: boolean }[]) => {
      const text = pageText(await PDFDocument.load((await render([{ kind: "table", columns: cols, rows }])).bytes), 0);
      // The characters of each piece of text drawn: four hexadecimal digits a glyph.
      return [...text.matchAll(/<([0-9A-Fa-f]+)> Tj/g)].map((m) => m[1]!.length / 4);
    };
    // An id of 66 characters: its last two stood alone on a line.
    const id = await lines([["first", `0x${"c8d1e4".repeat(10)}c8d1`]], [{ title: "Name", width: 0.72 }, { title: "Transaction", width: 0.28, mono: true }]);
    // Every line of it is about as long as the longest.
    const at = id.findIndex((_, i) => [2, 3].some((k) => id.slice(i, i + k).reduce((a, n) => a + n, 0) === 66 && Math.min(...id.slice(i, i + k)) * 10 >= Math.max(...id.slice(i, i + k)) * 9));
    expect(at, id.join(" ")).toBeGreaterThanOrEqual(0);
    // A number wider than its column gets the room from the ids beside it.
    const number = await lines([["0".repeat(40), "30698.518754452626717 ETH"]], [{ ...columns[0]!, width: 0.88 }, { ...columns[1]!, width: 0.12 }]);
    expect(number.some((n) => n >= 21 && n <= 25)).toBe(true);
  });

  it("gives a picture its words", async () => {
    const made = await render([{ kind: "graph", title: "The flow", picture: smallGraph(), caption: ["From the start to the end."] }]);
    expect(outline(made.tags)).toBe("Document(H3 Figure P P)");
    const figure = made.tags.kids.find((k) => "type" in k && k.type === "Figure");
    expect(figure && "alt" in figure ? figure.alt : "").toBe("The flow From the start to the end.");
  });

  it("writes the words of a line apart, so they are read and found as words", async () => {
    const made = await render([{ kind: "text", text: "three plain words" }]);
    const doc = await PDFDocument.load(made.bytes);
    // One piece of text for the line: its two spaces are in it.
    const line = pageText(doc, 0).split("/P <</MCID 0>> BDC")[1]!.split("EMC")[0]!;
    expect(line.match(/ Tj/g)).toHaveLength(1);
  });
});

describe("page breaks", () => {
  it("keep \"Who to ask\" and its words with the first address, whatever stands above them", async () => {
    const when = new Date(Date.UTC(2026, 0, 1));
    const place: Block = { kind: "place", n: "1", title: "Likely Example (exchange)", figure: "3 ETH", address: "0x84b48f9c7f7ebcc4768fe8eed72d13c920c7a7e7", meta: "Inferred, medium confidence", lines: [{ label: "Paid in by", text: `0x${"a1".repeat(32)}, whole transfer on chain: 33.20 ETH` }] };
    const words: Block = { kind: "text", style: "small", text: "Ask for the account behind each address, and to confirm the address is theirs: a label is not proof. ".repeat(3) };
    for (let n = 40; n < 60; n += 1) {
      const blocks: Block[] = [...Array.from({ length: n }, (): Block => ({ kind: "text", text: "A line." })), { kind: "heading", level: 2, text: "Who to ask" }, words, place];
      const made = await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles());
      // The entry is the last thing drawn, and never split: its page is the last one.
      expect(made.headingPages, String(n)).toEqual([made.pages]);
    }
  }, 60_000);
  it("never leave a heading at the foot of a page, whatever stands above it", async () => {
    const when = new Date(Date.UTC(2026, 0, 1));
    for (let n = 24; n < 60; n++) {
      const blocks: Block[] = [
        ...Array.from({ length: n }, (_, i): Block => ({ kind: "text", text: `Line ${i}` })),
        { kind: "heading", level: 2, text: "A part" },
        { kind: "heading", level: 3, text: "Its first piece" },
        { kind: "text", text: "Words that go on for a few lines. ".repeat(20) },
      ];
      const { headingPages: p } = await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles());
      expect(p[0], `after ${n} lines`).toBe(p[1]);
    }
  }, 60_000);

  // ADR-0116 addendum: a tall graph after a short text left the rest of its page empty.
  it("goes on with the text before a graph that has no room left on its page, and opens the next page with it", async () => {
    const when = new Date(Date.UTC(2026, 0, 1));
    const picture = graphPicture(bridge as unknown as AccountTraceView)!;
    const line = (_: unknown, i: number): Block => ({ kind: "text", text: `Line ${i}` });
    for (const before of [22, 28]) {
      const blocks: Block[] = [
        ...Array.from({ length: before }, line),
        { kind: "graph", title: "The flow of funds", picture, caption: ["What it shows."] },
        { kind: "heading", level: 2, text: "What comes after it" },
        ...Array.from({ length: 40 }, line),
        { kind: "heading", level: 2, text: "The last part" },
      ];
      const { headingPages: p } = await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles());
      expect(p, `after ${before} lines`).toEqual([2, 1, expect.any(Number)]);
      // A part that ends takes its graph with it: the next one's page comes after it.
      const { headingPages: q } = await renderPdfCounted(
        { title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks: [...blocks.slice(0, before + 1), { kind: "pagebreak" }, { kind: "heading", level: 1, text: "Next trace" }] },
        fontFiles(),
      );
      expect(q).toEqual([2, 3]);
    }
  }, 60_000);

  it("never leave a bullet at the foot of a page with its text over the leaf", async () => {
    const when = new Date(Date.UTC(2026, 0, 1));
    for (const words of [18, 40, 70])
      for (let n = 24; n < 60; n++) {
        const blocks: Block[] = [
          ...Array.from({ length: n }, (_, i): Block => ({ kind: "text", text: `Line ${i}` })),
          { kind: "list", items: ["word ".repeat(words).trim(), "word ".repeat(words).trim()] },
        ];
        const { bytes } = await renderPdfCounted({ title: "Test", footer: "Test", generatedAt: when, appVersion: null, blocks }, fontFiles());
        const doc = await PDFDocument.load(bytes);
        // A bullet is the only thing drawn with curves here: its text comes next on the same page.
        // A bullet is a dot, four curves; its text's first line comes right after it on that page.
        // (The last dot is the one in the page's header.)
        for (let k = 0; k < doc.getPageCount(); k++)
          for (const after of pageText(doc, k).split(/(?:[^\n]* c\n){4}/).slice(1, -1))
            expect(after.split(" BDC")[0], `items of ${words} words after ${n} lines`).toMatch(/LBody/);
      }
  }, 60_000);
});
