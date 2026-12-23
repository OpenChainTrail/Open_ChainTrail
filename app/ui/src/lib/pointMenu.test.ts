import { describe, expect, it } from "vitest";
import { type MenuContext, markMenu, menuItems, pointBar, pointMenu } from "./pointMenu";
import { EMPTY_WORKSPACE, changed } from "./workspace";

const base: MenuContext = {
  view: "graph",
  id: "a",
  group: false,
  openedGroup: null,
  pinned: false,
  hasOnward: true,
  start: false,
  ws: EMPTY_WORKSPACE,
  address: "bc1qexample",
  txid: null,
  caseOpen: false,
  next: null,
  addressHref: "#/address/bc1qexample",
};
const labels = (c: MenuContext) => menuItems(pointMenu(c)).map((i) => i.label);

describe("the menu of a point", () => {
  it("offers the same view actions in the Graph and the 3D view, each with its own extras", () => {
    const graph = labels(base);
    const space = labels({ ...base, view: "space" });
    for (const x of ["Highlight its route", "Show only its routes", "Hide what follows it", "Mark red", "Open address", "Copy the address"]) {
      expect(graph).toContain(x);
      expect(space).toContain(x);
    }
    expect(graph).toContain("Pin it here");
    expect(space).not.toContain("Pin it here");
    expect(space).toContain("Fly to it");
    expect(graph).not.toContain("Fly to it");
  });

  it("opens the branches too small to be drawn beside the main route, only where there are any", () => {
    expect(labels({ ...base, smaller: 5 })).toContain("Show the 5 smaller");
    expect(labels(base).some((l) => l.includes("smaller"))).toBe(false);
  });

  it("says what undoes an action once it is on", () => {
    let ws = changed(EMPTY_WORKSPACE, { kind: "lit", id: "a" });
    ws = changed(ws, { kind: "only", id: "a" });
    ws = changed(ws, { kind: "cut", id: "a", on: true });
    ws = changed(ws, { kind: "mark", id: "a", colour: "blue" });
    const l = labels({ ...base, ws, pinned: true });
    expect(l).toEqual(expect.arrayContaining(["Stop highlighting its route", "Show everything", "Show what follows it", "Unpin it", "Remove the mark"]));
    const blue = menuItems(pointMenu({ ...base, ws })).find((i) => i.colour === "blue");
    expect(blue?.checked).toBe(true);
  });

  it("leaves out what does not apply", () => {
    // The start: its onward branch is the whole trace.
    expect(labels({ ...base, start: true })).not.toContain("Hide what follows it");
    // A point the funds stopped at.
    expect(labels({ ...base, hasOnward: false })).not.toContain("Hide what follows it");
    // A transaction: copied by its id, no address page.
    const tx = labels({ ...base, address: null, txid: "ab".repeat(32), addressHref: null });
    expect(tx).toContain("Copy the transaction id");
    expect(tx).not.toContain("Open address");
    // A finding only with a case open.
    expect(labels(base)).not.toContain("Add to a finding…");
    expect(labels({ ...base, caseOpen: true })).toContain("Add to a finding…");
    // A note, kept in the case, only with a case open; one already written is edited.
    expect(labels(base)).not.toContain("Add a note…");
    expect(labels({ ...base, caseOpen: true })).toContain("Add a note…");
    expect(labels({ ...base, caseOpen: true, noted: true })).toContain("Edit your note…");
    // A point drawn out of an opened group can close it again.
    expect(labels({ ...base, openedGroup: "group:x:exchange" })).toContain("Close its group");
  });

  it("a group or run offers to open it, and nothing that needs one point", () => {
    expect(labels({ ...base, id: "group:x:exchange", group: true })).toEqual(["Open the group"]);
  });

  it("offers to follow the next trace on this board at an end, once, and never past the limit (ADR-0074)", () => {
    const next = { label: "Trace onward from here", href: "#/trace?x" };
    const offered = menuItems(pointMenu({ ...base, next, follow: { followed: null, full: false } }));
    expect(offered.find((i) => i.action === "follow")?.label).toBe("Follow from here, on this board");
    // The link stays, saying it opens a page of its own.
    expect(offered.find((i) => i.action === "trace")?.label).toBe("Start a new trace from here (new page)");
    const done = menuItems(pointMenu({ ...base, next, follow: { followed: 2, full: false } }));
    expect(done.some((i) => i.action === "follow")).toBe(false);
    expect(done.find((i) => i.action === "show-follow")?.label).toBe("Show trace 2, followed from it");
    expect(menuItems(pointMenu({ ...base, next, follow: { followed: null, full: true } })).some((i) => i.action === "follow")).toBe(false);
    // A point on the way: the trace goes on from there already; only the link.
    const onTheWay = menuItems(pointMenu({ ...base, next, follow: null }));
    expect(onTheWay.some((i) => i.action === "follow")).toBe(false);
    expect(onTheWay.find((i) => i.action === "trace")?.label).toBe("Trace onward from here");
  });

  it("a trace from the point is a link, as on its card", () => {
    const items = menuItems(pointMenu({ ...base, next: { label: "Trace onward from here", href: "#/trace?x" } }));
    expect(items.find((i) => i.action === "trace")?.href).toBe("#/trace?x");
  });
});

describe("an end too busy to follow", () => {
  it("says so in the menu and the bar, with the trace form where there is one", () => {
    const why = "Most likely too busy to follow: the source counts 3,216 token transfers.";
    const m = pointMenu({ ...base, next: null, follow: null, busy: { why, href: "#/form" } });
    const item = menuItems(m).find((i) => i.action === "busy")!;
    expect(item).toMatchObject({ label: "Most likely too busy to follow: open the trace form", href: "#/form", title: why });
    // The bar's button opens the details, never another page.
    expect(pointBar(m)[0]).toMatchObject({ text: "Too busy", item: { label: "Too busy to follow: open its details", title: why } });
    expect(pointBar(m)[0]!.item.href).toBeUndefined();
    expect(menuItems(pointMenu({ ...base, busy: { why, href: null } })).find((i) => i.action === "busy")!.label).toBe("Most likely too busy to follow");
  });
  it("“Mark” opens the marks alone", () => {
    const marks = (m: ReturnType<typeof pointMenu>) => menuItems(markMenu(m)).map((i) => i.action);
    expect(marks(pointMenu({ ...base, caseOpen: true }))).toEqual(["mark", "mark", "mark", "mark"]);
    expect(marks(pointMenu({ ...base, ws: { ...base.ws, marks: { [base.id]: "red" } } }))).toEqual(["mark", "mark", "mark", "mark", "unmark"]);
  });
});

describe("the bar of a point", () => {
  const next = { label: "Trace onward from here", href: "#/trace?x" };
  const cases: [string, MenuContext][] = [
    ["a point on the way", base],
    ["an end that can be followed", { ...base, hasOnward: false, next, follow: { followed: null, full: false } }],
    ["the board full", { ...base, next, follow: { followed: null, full: true } }],
    ["what follows it hidden", { ...base, ws: changed(EMPTY_WORKSPACE, { kind: "cut", id: "a", on: true }) }],
    ["the start", { ...base, start: true }],
    ["a transaction", { ...base, address: null, txid: "ab".repeat(32), addressHref: null }],
    ["a group", { ...base, id: "group:x:exchange", group: true }],
  ];
  it.each(cases)("%s: offers only its menu's own commands, in a word each", (_, c) => {
    const menu = pointMenu(c);
    const bar = pointBar(menu);
    expect(bar.length).toBeGreaterThan(0);
    for (const b of bar) {
      expect(menuItems(menu)).toContainEqual(b.item);
      expect(b.text).toMatch(/^[A-Z][a-z]+( [a-z]+)?$/);
    }
  });

  it("puts Follow first where the point can be followed, then Hide, Mark and Address", () => {
    const at = (c: MenuContext) => pointBar(pointMenu(c)).map((b) => b.text);
    expect(at(base)).toEqual(["Hide", "Mark", "Address"]);
    expect(at({ ...base, hasOnward: false, next, follow: { followed: null, full: false } })).toEqual(["Follow", "Mark", "Address"]);
    expect(at({ ...base, id: "group:x:exchange", group: true })).toEqual(["Open"]);
  });
});
