import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, describe, expect, it, vi } from "vitest";
import silkRoad from "../../fixtures/btc_trace_silkroad.json";
import made from "../../fixtures/synthetic-eth_trace_forward.json";
import type { AnyTrace } from "../lib/graph";
import { toTrace } from "../lib/model";
import { DetailsPanel } from "./DetailsPanel";

vi.mock("react", async (original) => ({ ...(await original<typeof import("react")>()), useSyncExternalStore: (_: unknown, now: () => unknown) => now() }));

const card = (v: unknown, pick: (n: ReturnType<typeof toTrace>["graph"]["nodes"][number]) => boolean) => {
  const t = toTrace(v as AnyTrace);
  const node = t.graph.nodes.find(pick)!;
  return renderToStaticMarkup(<DetailsPanel trace={t} display={null} onExpand={() => {}} selection={{ type: "node", id: node.id }} selectedLead={null} onClose={() => {}} />).replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
};

describe("what a confidence mark on a point's card rates", () => {
  beforeAll(() => vi.stubGlobal("window", { location: { hash: "", search: "" }, matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }) }));

  it("is never an identification of an address nobody names, though the money there is a fact", () => {
    const t = toTrace(made as unknown as AnyTrace);
    const unnamed = t.graph.nodes.filter((n) => n.entity === null && n.confidence !== null);
    expect(unnamed.length).toBeGreaterThan(0);
    for (const n of unnamed) expect(card(made, (x) => x.id === n.id)).not.toContain("identification");
    const named = t.graph.nodes.find((n) => n.entity !== null && n.confidence !== null && !n.lead);
    if (named) expect(card(made, (x) => x.id === named.id)).toContain("identification");
  });

  it("is said for the name and for the route apart where a label of its own names the end", () => {
    expect(card(silkRoad, (n) => n.address === "1BBqjKsYuLEUE9Y5WzdbzCtYzCiQgHqtPN")).toMatch(/Name: Low confidence .*Route: Medium confidence/);
  });
});
