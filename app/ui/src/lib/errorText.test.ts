import { describe, expect, it } from "vitest";
import { MESSAGE_MAX, messageParts, shortMessage } from "./errorText";
import { ApiError, asServiceError } from "../api/client";

describe("error messages as a page prints them", () => {
  it("keeps the technical part apart from the sentence to read", () => {
    expect(messageParts("Not answering right now. Try again in a minute. (Detail: a did not answer (Detail: eof).)")).toEqual({
      said: "Not answering right now. Try again in a minute.",
      detail: "a did not answer (Detail: eof)",
    });
    expect(messageParts("Not found (check for a typo).")).toEqual({ said: "Not found (check for a typo).", detail: null });
  });

  it("keeps every message the app writes whole", () => {
    const m = "This case file is damaged: invalid type: string \"AAAA … AAAA\", expected u32 at line 1 column 1048583";
    expect(shortMessage(m)).toBe(m);
    const at = "x".repeat(MESSAGE_MAX);
    expect(shortMessage(at)).toBe(at);
  });

  it("cuts a flood to its start and its end", () => {
    const flood = `bad request: invalid type: string "${"A".repeat(20 * 1024 * 1024)}", expected u32 at line 1 column 20971540`;
    const t0 = performance.now();
    const s = shortMessage(flood);
    expect(performance.now() - t0).toBeLessThan(500);
    expect(s.length).toBeLessThanOrEqual(MESSAGE_MAX);
    expect(s.startsWith("bad request: invalid type: string")).toBe(true);
    expect(s).toContain(" … ");
    expect(s.endsWith("expected u32 at line 1 column 20971540")).toBe(true);
  });

  it("never cuts a character in half", () => {
    const s = shortMessage("😀".repeat(MESSAGE_MAX));
    expect(s.length).toBeLessThanOrEqual(MESSAGE_MAX);
    expect(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/.test(s)).toBe(false);
  });

  it("is applied to every error the service sends", () => {
    const e = new ApiError({ kind: "invalid_input", message: "B".repeat(5 * MESSAGE_MAX) });
    expect(e.message.length).toBeLessThanOrEqual(MESSAGE_MAX);
    expect(asServiceError({ kind: "internal", message: "C".repeat(5 * MESSAGE_MAX) }).message.length).toBeLessThanOrEqual(MESSAGE_MAX);
    expect(asServiceError(new Error("D".repeat(5 * MESSAGE_MAX))).message.length).toBeLessThanOrEqual(MESSAGE_MAX);
  });
});
