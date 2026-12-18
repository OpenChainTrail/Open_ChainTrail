import { describe, expect, it } from "vitest";
import { fontFiles } from "./fonts";
import { renderPdfCounted } from "./pdf";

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
