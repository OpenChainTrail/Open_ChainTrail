import { PDFDocument } from "pdf-lib";
import { describe, expect, it } from "vitest";
import type { CaseFile, CasePicture, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import { PICTURES_CSV, bundleFiles, bundleReadme, pictureFileName, picturesCsv } from "./bundle";
import { fontFiles } from "./fonts";
import { renderHtml } from "./html";
import { toTrace } from "./model";
import { renderPdf } from "./pdf";
import { solidPng } from "./png.test-util";
import { type Block, caseReport, type ReportPicture, traceReport } from "./report";
import { paperReport } from "./reportPaper";
import { routeLeads } from "./reportSections";
import { shortReport } from "./reportShort";
import { sha256Hex } from "./sha256";
import { OWN_HEADING, SUPPLIED_HEADING, pictureTitle } from "./snips";
import { picturesSheet } from "./workbook";

const t = toTrace(forward as unknown as TraceView);
const main = routeLeads(t);
const png = solidPng(40, 20);

let n = 0;
const pic = (over: Partial<CasePicture> = {}): ReportPicture => ({
  id: `p${++n}`,
  kind: "view",
  trace: "t1",
  view: "graph",
  shows: `Graph, picture ${n}`,
  words: "",
  taken_at: 1_797_000_000 + n,
  format: "png",
  width: 40,
  height: 20,
  bytes: png.length,
  sha256: sha256Hex(png),
  ...over,
  image: { bytes: png, format: "png", width: 40, height: 20 },
  original: png,
  problem: null,
});

const images = (blocks: Block[]) => blocks.flatMap((b, i) => (b.kind === "image" && b.picture ? [{ i, id: b.picture.id, part: b.picture.part }] : []));
const at = (blocks: Block[], f: (b: Block) => boolean) => blocks.findIndex(f);

describe("pictures in a trace's report (ADR-0075 points 6 and 9)", () => {
  it("prints a picture of a main route after that route, a 3D one with the 3D part and the rest under Your pictures", () => {
    const route = pic({ lead: main[0] });
    const space = pic({ view: "space" });
    const own = pic({ own: true, lead: main[0] });
    const out = pic({ lead: main[0], left_out: true });
    const doc = traceReport(t, { pictures: [own, space, route, out] });
    const got = images(doc.blocks);
    expect(got.map((x) => x.id)).not.toContain(out.id);
    const routeAt = at(doc.blocks, (b) => b.kind === "route");
    const r = got.find((x) => x.id === route.id)!;
    expect(r.i).toBeGreaterThan(routeAt);
    expect(r.part).toMatch(/^Forward trace from .*: the main route$/);
    const ownHead = at(doc.blocks, (b) => b.kind === "heading" && b.text === OWN_HEADING);
    expect(ownHead).toBeGreaterThan(r.i);
    expect(got.find((x) => x.id === own.id)!.i).toBeGreaterThan(ownHead);
    expect(got.find((x) => x.id === space.id)).toBeDefined();
    // Without pictures the report is as it was.
    expect(traceReport(t).blocks.some((b) => b.kind === "image" && b.picture)).toBe(false);
  });

  it("prints a picture of another lead in that lead's details, and prints those details in full", () => {
    const other = t.leads.findIndex((_, i) => !main.includes(i));
    if (other < 0) return;
    const p = pic({ lead: other });
    const doc = traceReport(t, { pictures: [p] });
    const got = images(doc.blocks);
    expect(got).toHaveLength(1);
    expect(got[0]!.part).toMatch(/^Forward trace from .*: place \d+$/);
  });

  it("says when a picture's file is gone or changed, and prints no picture for it", () => {
    const p = { ...pic({ own: true }), image: null, problem: "Its file changed after it was taken: left out." };
    const doc = paperReport(t, { pictures: [p] });
    expect(images(doc.blocks)).toEqual([]);
    expect(doc.blocks.some((b) => b.kind === "text" && b.text === `${pictureTitle(p)}: Its file changed after it was taken: left out.`)).toBe(true);
  });

  it("lays out in the PDF and the HTML, each picture with its caption and its kind of file", async () => {
    const doc = paperReport(t, { pictures: [pic({ lead: main[0], words: "the sweep" })] });
    const bytes = await renderPdf(doc, fontFiles());
    expect((await PDFDocument.load(bytes)).getPageCount()).toBeGreaterThan(1);
    const html = renderHtml(doc);
    expect(html).toContain('src="data:image/png;base64,');
    expect(html).toContain("the sweep");
    const jpeg = renderHtml({ ...doc, blocks: doc.blocks.map((b) => (b.kind === "image" && b.picture ? { ...b, format: "jpeg" as const } : b)) });
    expect(jpeg).toContain('src="data:image/jpeg;base64,');
  }, 30_000);

  it("lists them on the workbook's Pictures sheet in report order, and the short report names them in a line", () => {
    const a = pic({ lead: main[0], words: "mine" });
    const b = pic({ own: true });
    const doc = paperReport(t, { pictures: [b, a] });
    const sheet = picturesSheet(doc)!;
    expect(sheet.name).toBe("Pictures");
    expect(JSON.stringify(sheet)).toContain(a.sha256);
    expect(picturesSheet(paperReport(t))).toBeNull();
    const short = shortReport(t, { pictures: [a, b, pic({ left_out: true })] });
    expect(short.blocks.some((x) => x.kind === "text" && x.text.startsWith("The full report has 2 pictures of this trace's views"))).toBe(true);
    expect(short.blocks.some((x) => x.kind === "image" && x.picture)).toBe(false);
  });
});

describe("pictures in a case's report", () => {
  const file = {
    format: "chaintrail-case",
    version: 4,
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
  } as CaseFile;

  it("gives the supplied ones a part of their own at the end, marked as supplied", () => {
    const s = pic({ kind: "supplied", trace: undefined, view: undefined, shows: "", words: "the exchange's reply" });
    const doc = caseReport(file, [], new Date(), { pictures: [s, pic({ kind: "supplied", trace: undefined, words: "left", left_out: true })] });
    const head = at(doc.blocks, (b) => b.kind === "heading" && b.text === SUPPLIED_HEADING);
    expect(head).toBeGreaterThan(0);
    const got = images(doc.blocks);
    expect(got).toEqual([{ i: got[0]!.i, id: s.id, part: SUPPLIED_HEADING }]);
    expect(got[0]!.i).toBeGreaterThan(head);
  });
});

describe("pictures in the evidence bundle", () => {
  it("are each file as taken, listed in pictures.csv, and summed in SHA256SUMS", () => {
    const a = pic({ crop: { x: 1, y: 2, width: 30, height: 10 }, words: 'a "quoted" word' });
    const parts = {
      app: "OpenChainTrail test",
      subject: "forward",
      made: new Date(Date.UTC(2026, 11, 19)),
      pdf: new Uint8Array([37, 80, 68, 70]),
      html: "<!doctype html><title>report</title>",
      json: "{}",
      leads: "",
      facts: null,
      traceRequests: null,
      check: null,
      pictures: [{ p: a, bytes: png }],
    };
    const { files } = bundleFiles(parts);
    const names = files.map(([x]) => x);
    expect(names).toContain(pictureFileName(a));
    expect(names).toContain(PICTURES_CSV);
    const sums = new TextDecoder().decode(files.at(-1)![1]);
    expect(sums).toContain(`${sha256Hex(png)}  ${pictureFileName(a)}`);
    const csv = picturesCsv([{ p: a }]);
    expect(csv).toContain('"a ""quoted"" word"');
    expect(csv).toContain("1 2 30 10");
    expect(bundleReadme(parts)).toContain("pictures/");
  });
});
