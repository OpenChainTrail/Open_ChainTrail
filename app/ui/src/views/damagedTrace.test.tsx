import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import type { CaseTraceView } from "../api/types";
import { DAMAGED_TRACE, DamagedWays } from "./CaseTraceView";

const saved = (request: unknown) =>
  ({
    case_id: "c1",
    case_title: "Case",
    entry: { id: "t1", kind: "bitcoin", title: "Seed" },
    request,
    view: {},
    view_state: null,
  }) as unknown as CaseTraceView;

it("offers a damaged saved trace's ways on: run it again, back to the case (review 5, security m4)", () => {
  expect(DAMAGED_TRACE).toMatch(/^This saved trace cannot be shown: its file is damaged or was changed outside ChainTrail\./);
  const txid = "a".repeat(64);
  const html = renderToStaticMarkup(<DamagedWays id="c1" saved={saved({ txid, direction: "forward" })} />);
  expect(html).toContain("Run again with current data");
  expect(html).toContain(txid);
  expect(html).toContain('href="#/case/c1"');
  // A request too damaged to run again: only the way back.
  const back = renderToStaticMarkup(<DamagedWays id="c1" saved={saved(null)} />);
  expect(back).not.toContain("Run again");
  expect(back).toContain("Back to the case");
});
