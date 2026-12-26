import { describe, expect, it } from "vitest";
import type { CaseFile, CasePicture, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import large from "../../fixtures/btc_trace_large.json";
import { leadPath, nodeById } from "./graph";
import { toTrace } from "./model";
import { jpegHead, solidPng } from "./png.test-util";
import { routeLeads } from "./reportSections";
import { sha256Hex } from "./sha256";
import {
  MAX_HELD,
  OWN_HEADING,
  SUPPLIED_NOTE,
  byTrace,
  canMoveToOwn,
  changeHeld,
  cropFrom,
  fromBase64,
  heldPictures,
  holdPicture,
  inOrder,
  leadNumber,
  orderHeld,
  pictureCaption,
  pictureHeader,
  placeInTrace,
  restoreHeld,
  routePosition,
  snipShows,
  takeHeld,
  toBase64,
  trayParts,
} from "./snips";

const t = toTrace(forward as unknown as TraceView);
const big = toTrace(large as unknown as TraceView);

let n = 0;
const snip = (over: Partial<CasePicture> = {}): CasePicture => ({
  id: `p${++n}`,
  kind: "view",
  trace: "t1",
  view: "graph",
  shows: "Graph",
  words: "",
  taken_at: 1_797_000_000 + n,
  format: "png",
  width: 100,
  height: 50,
  bytes: 10,
  sha256: "ab".repeat(32),
  ...over,
});

/** A lead of `tr` that is not drawn as a main route, if there is one. */
const otherLead = (tr: typeof t) => tr.leads.findIndex((_, i) => !routeLeads(tr).includes(i));

describe("a snip's caption (ADR-0075 point 3)", () => {
  it("numbers leads as the reports do, largest first", () => {
    const order = big.leads.map((l, i) => ({ l, i })).sort((a, b) => (b.l.equiv > a.l.equiv ? 1 : b.l.equiv < a.l.equiv ? -1 : 0));
    order.forEach((x, k) => expect(leadNumber(big, x.i)).toBe(k + 1));
  });

  it("says the tab, the lead chosen with its share, whose trace it is and what was hidden", () => {
    const i = routeLeads(t)[0]!;
    const l = t.leads[i]!;
    const shows = snipShows({ view: "graph", trace: t, lead: i, follow: null, hidden: 0 });
    expect(shows.startsWith(`Graph, lead ${leadNumber(t, i)} (${l.title}, `)).toBe(true);
    expect(shows).toMatch(/% of the traced amount\)$/);
    expect(snipShows({ view: "space", trace: t, lead: i, follow: 2, hidden: 3 })).toMatch(/^3D, lead \d+ of trace 2, followed on by you \(.*\), 3 points hidden by you$/);
    expect(snipShows({ view: "route", trace: t, lead: null, follow: null, hidden: 1 })).toBe("Route map, 1 point hidden by you");
  });

  it("prints the investigator's words as theirs, and a supplied picture as supplied", () => {
    const own = pictureCaption(snip({ shows: "Graph, lead 1", words: "the sweep" }));
    expect(own[0]).toMatch(/^Graph, lead 1, taken .* UTC\. Taken in OpenChainTrail; the caption is written from what was chosen on screen, not read from the picture\.$/);
    expect(own).toContain("In the words of the person who took it: the sweep");
    expect(own.at(-1)).toBe(`SHA-256 of the picture as taken: ${"ab".repeat(32)}`);
    expect(pictureCaption(snip({ crop: { x: 0, y: 0, width: 10, height: 10 } }))[0]).toContain("; a part of the picture as taken.");
    const supplied = pictureCaption(snip({ kind: "supplied", trace: undefined, view: undefined, shows: "", words: "the exchange's reply" }));
    expect(supplied[0]).toBe("What it shows, in the words of the person making this report: the exchange's reply");
    expect(supplied).toContain(SUPPLIED_NOTE);
    expect(SUPPLIED_NOTE).toContain("OpenChainTrail did not make or check it");
  });

  it("gives a supplied picture's fingerprints: of the file as kept, and as added where details were taken out (ADR-0090)", () => {
    const base = { kind: "supplied" as const, trace: undefined, view: undefined, shows: "", words: "photo" };
    expect(pictureCaption(snip(base)).at(-1)).toBe(`SHA-256 of the file as added: ${"ab".repeat(32)}`);
    const cleaned = pictureCaption(snip({ ...base, hidden: { found: ["location"], added_sha256: "cd".repeat(32) } }));
    expect(cleaned.at(-2)).toMatch(/^SHA-256 of the file as kept: (ab){32}\. OpenChainTrail took out the details a camera or phone hides in a file/);
    expect(cleaned.at(-1)).toBe(`SHA-256 of the file as added: ${"cd".repeat(32)}`);
    const kept = pictureCaption(snip({ ...base, hidden: { found: ["location", "camera"], kept: true } }));
    expect(kept.at(-1)).toBe(`SHA-256 of the file as added: ${"ab".repeat(32)}. The file keeps the details a camera or phone hides in it, as the person making this report chose.`);
  });
});

describe("where a picture goes and in what order (ADR-0075 point 6)", () => {
  const main = routeLeads(t);
  const first = main[0]!;
  const path = [...leadPath(t, first).nodes];
  const byHop = path.map((id) => nodeById(t, id)!).sort((a, b) => a.hop - b.hop);

  it("is placed by what it shows", () => {
    const other = otherLead(t);
    const ps = [
      snip({ lead: first }),
      snip({ view: "space", lead: first }),
      snip({ lead: first, own: true }),
      snip({ lead: first, follow: 2 }),
      snip({ lead: first, left_out: true }),
      snip({ kind: "supplied", trace: undefined, words: "x" }),
      snip({}),
      ...(other >= 0 ? [snip({ lead: other })] : []),
    ];
    const placed = placeInTrace(ps, t, main);
    expect(placed.main.get(first)?.map((p) => p.id)).toEqual([ps[0]!.id]);
    expect(placed.space.map((p) => p.id)).toEqual([ps[1]!.id]);
    expect(placed.own.map((p) => p.id).sort()).toEqual([ps[2]!.id, ps[3]!.id, ps[6]!.id].sort());
    if (other >= 0) {
      expect(placed.lead.get(other)?.map((p) => p.id)).toEqual([ps[7]!.id]);
      // A report without the leads' details puts it under "Your pictures".
      expect(placeInTrace(ps, t, main, false).own.map((p) => p.id)).toContain(ps[7]!.id);
    }
  });

  it("goes along the route, then by the time taken, then where the investigator put it", () => {
    const late = snip({ lead: first, points: [byHop[0]!.id], taken_at: 2_000_000_000 });
    const early = snip({ lead: first, points: [byHop.at(-1)!.id], taken_at: 1_000_000_000 });
    const none = snip({ lead: first, taken_at: 1_500_000_000 });
    expect(routePosition(late, t)).toBe(byHop[0]!.hop);
    expect(routePosition(none, t)).toBe(Infinity);
    const along = byHop[0]!.hop < byHop.at(-1)!.hop ? [late, early, none] : [early, late, none];
    expect(inOrder([none, early, late], t).map((p) => p.id)).toEqual(along.map((p) => p.id));
    // The investigator's place wins; the others keep their order in the places left.
    const placed = { ...none, place: 1 };
    expect(inOrder([early, late, placed], t).map((p) => p.id)).toEqual([placed.id, ...along.filter((p) => p !== none).map((p) => p.id)]);
  });

  it("goes to the followed trace it is of when the report prints it, as that trace names its points", () => {
    const p = snip({ lead: 0, follow: 2, points: ["t2~a", "t3~b", "c"] });
    const kept = byTrace([p], new Set([2]));
    expect(kept.first).toEqual([]);
    expect(kept.followed.get(2)?.[0]).toMatchObject({ follow: undefined, points: ["a"] });
    expect(byTrace([p], new Set()).first).toEqual([p]);
  });

  it("lists the tray's parts in report order, the left-out ones last", () => {
    const parts = trayParts([snip({ lead: first }), snip({ view: "space" }), snip({ own: true }), snip({ left_out: true })], t, main);
    expect(parts.map((x) => x.key)).toEqual([`main:${first}`, "space", "own", "left-out"]);
    expect(parts[0]!.title).toBe(`After the main route to lead ${leadNumber(t, first)} (${t.leads[first]!.title})`);
    expect(parts[2]!.title).toBe(OWN_HEADING);
    expect(canMoveToOwn(snip())).toBe(true);
    expect(canMoveToOwn(snip({ own: true }))).toBe(false);
    expect(canMoveToOwn(snip({ kind: "supplied" }))).toBe(false);
  });
});

describe("a picture's file", () => {
  it("gives its kind and size from its own header", () => {
    expect(pictureHeader(solidPng(30, 20))).toEqual({ format: "png", width: 30, height: 20 });
    expect(pictureHeader(jpegHead(640, 480))).toEqual({ format: "jpeg", width: 640, height: 480 });
    expect(pictureHeader(new TextEncoder().encode("GIF89a........................"))).toBeNull();
  });

  it("is cropped in its own pixels, inside it, and never to a sliver", () => {
    expect(cropFrom({ x: 10, y: 10 }, { x: 60, y: 35 }, { width: 100, height: 50 }, { width: 200, height: 100 })).toEqual({ x: 20, y: 20, width: 100, height: 50 });
    expect(cropFrom({ x: 90, y: 40 }, { x: 140, y: 90 }, { width: 100, height: 50 }, { width: 200, height: 100 })).toEqual({ x: 180, y: 80, width: 20, height: 20 });
    expect(cropFrom({ x: 1, y: 1 }, { x: 3, y: 3 }, { width: 100, height: 50 }, { width: 200, height: 100 })).toBeNull();
  });

  it("goes through base64 unchanged", () => {
    const png = solidPng(5, 5);
    expect(fromBase64(toBase64(png))).toEqual(png);
  });
});

describe("pictures kept in this window for a trace outside a case", () => {
  it("are kept with their fingerprint, changed, ordered and handed to a case", () => {
    const key = "test|forward|x|1";
    const png = solidPng(4, 3);
    const a = holdPicture(key, { kind: "view", trace: undefined, view: "graph", shows: "Graph", words: "", taken_at: 1 }, png);
    const b = holdPicture(key, { kind: "view", view: "river", shows: "River", words: "", taken_at: 2 }, png);
    if (typeof a === "string" || typeof b === "string") throw new Error("not kept");
    expect(a).toMatchObject({ format: "png", width: 4, height: 3, bytes: png.length, sha256: sha256Hex(png) });
    expect(holdPicture(key, { kind: "view", shows: "x", words: "", taken_at: 3 }, new Uint8Array([1, 2, 3]))).toBe("This is not a PNG or JPEG picture.");
    orderHeld(key, [b.id, a.id]);
    expect(heldPictures(key).map((p) => p.place)).toEqual([2, 1]);
    // Moved to "Your pictures", it starts at the end there.
    changeHeld(key, a.id, { own: true, words: " mine ", left_out: true, crop: { x: 0, y: 0, width: 2, height: 2 } });
    expect(heldPictures(key)[0]).toMatchObject({ own: true, words: "mine", left_out: true, place: undefined, crop: { x: 0, y: 0, width: 2, height: 2 } });
    changeHeld(key, a.id, { whole: true, left_out: false });
    expect(heldPictures(key)[0]).toMatchObject({ crop: undefined, left_out: undefined });
    const taken = takeHeld(key);
    expect(taken).toHaveLength(2);
    expect(heldPictures(key)).toEqual([]);
    restoreHeld(key, taken.slice(1));
    expect(heldPictures(key).map((p) => p.id)).toEqual([b.id]);
    takeHeld(key);
  });

  it("are at most a few for one trace", () => {
    const key = "test|limit";
    const png = solidPng(2, 2);
    for (let i = 0; i < MAX_HELD; i++) expect(typeof holdPicture(key, { kind: "view", shows: "x", words: "", taken_at: i }, png)).toBe("object");
    expect(holdPicture(key, { kind: "view", shows: "x", words: "", taken_at: 0 }, png)).toMatch(/^At most/);
    takeHeld(key);
  });
});

describe("the case page's pictures", () => {
  it("lists each saved trace's in report order, then the supplied ones", async () => {
    const { casePictureParts } = await import("../components/CasePictures");
    const first = routeLeads(t)[0]!;
    const file = {
      traces: [
        { id: "t1", title: "Forward from abc" },
        { id: "t2", title: "Forward from def" },
      ],
      pictures: [
        snip({ trace: "t1", lead: first }),
        snip({ trace: "t2" }),
        snip({ kind: "supplied", trace: undefined, words: "reply" }),
        snip({ kind: "supplied", trace: undefined, words: "old", left_out: true }),
      ],
    } as unknown as CaseFile;
    const views = new Map([["t1", { view: forward as unknown as TraceView } as never]]);
    const parts = casePictureParts(file, views);
    expect(parts.map((p) => p.key)).toEqual([`t1:main:${first}`, "t2:all", "supplied", "supplied:left-out"]);
    expect(parts[0]!.title).toMatch(/^Forward from abc: after the main route to lead \d+/);
    expect(parts[1]!.title).toBe("Forward from def: in the order taken (the saved trace could not be read)");
  });
});
