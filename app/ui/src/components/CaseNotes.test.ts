import { expect, it } from "vitest";
import { ApiError } from "../api/client";
import type { CaseFile } from "../api/types";
import { AnswerOrder, caseReadFailed } from "./CaseNotes";

const file = { id: "c1", title: "Case" } as unknown as CaseFile;

it("keeps the open case when a read fails, and forgets it only when it is gone (audit UI-4)", () => {
  const open = { file, error: null, loading: false };
  const offline = caseReadFailed(open, new ApiError({ kind: "unavailable", message: "offline" }));
  expect(offline.file).toBe(file);
  expect(offline.error).toBeInstanceOf(ApiError);
  const gone = caseReadFailed(open, new ApiError({ kind: "not_found", message: "no such case" }));
  expect(gone.file).toBeNull();
});

it("drops a read's answer overtaken by a change saved meanwhile (audit UI-4)", () => {
  const order = new AnswerOrder();
  const read = order.ask();
  order.heard();
  expect(order.current(read)).toBe(false);
  const again = order.ask();
  expect(order.current(again)).toBe(true);
  // A read overtaken by a later read.
  const first = order.ask();
  const second = order.ask();
  expect(order.current(first)).toBe(false);
  expect(order.current(second)).toBe(true);
});
