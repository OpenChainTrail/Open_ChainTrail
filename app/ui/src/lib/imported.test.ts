import { describe, expect, it } from "vitest";
import type { Verification } from "../api/types";
import { IMPORTED_CHECKED_BADGE, clearsImported, isImported, isImportedChecked } from "./imported";

const v = (over: Partial<Verification>): Verification =>
  ({ findings: [], gaps: [], checked: {}, verified_at: 0, ...over }) as unknown as Verification;

describe("imported traces", () => {
  it("is marked only when the entry says so", () => {
    expect(isImported({ imported: true })).toBe(true);
    expect(isImported({})).toBe(false);
    expect(isImported({ imported: false })).toBe(false);
  });

  it("after a pass, says the facts were checked here and the result is the file's (audit LA-6)", () => {
    expect(isImportedChecked({ imported_checked: true })).toBe(true);
    expect(isImportedChecked({ imported: true, imported_checked: true })).toBe(false);
    expect(isImportedChecked({})).toBe(false);
    expect(IMPORTED_CHECKED_BADGE).toContain("its facts were checked here; its result is the file's");
  });

  it("loses the mark only on a full pass", () => {
    expect(clearsImported(v({}))).toBe(true);
    expect(clearsImported(v({ gaps: ["tokens"] as never }))).toBe(false);
    expect(clearsImported(v({ findings: [{ severity: "unverified" }] as never }))).toBe(false);
    expect(clearsImported(v({ findings: [{ severity: "mismatch" }] as never }))).toBe(false);
  });
});
