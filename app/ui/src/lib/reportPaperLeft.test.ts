import { expect, it, vi } from "vitest";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import type { AnyTrace } from "./graph";
import { paperReport } from "./reportPaper";

// No recorded trace has more payments to one company than are printed: one is printed here.
vi.mock("./reportAnswer", async (original) => ({ ...(await original<typeof import("./reportAnswer")>()), PAYMENTS_SHOWN: 1 }));

it("says how many of a company's payments are only in the Excel report", () => {
  expect(JSON.stringify(paperReport(exchange10 as unknown as AnyTrace).blocks)).toContain('"2 smaller payments are in the Excel report."');
});
