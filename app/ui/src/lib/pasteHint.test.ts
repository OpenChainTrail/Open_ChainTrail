import { describe, expect, it } from "vitest";
import { pasteHint } from "./pasteHint";
import { toRequest } from "./btcForm";
import { fromParams } from "./btcForm";

const id = "0d73217df04c30ac97803ad62b04ee78f468111f720ff7f4835c98f876f193ca";

describe("a paste that cannot be an id", () => {
  it("says how long it is and how long an id is", () => {
    expect(pasteHint(id.slice(1))).toBe("This has 63 characters; a transaction id has 64: one is missing. Copy it again, all of it.");
    expect(pasteHint(`0x${id}ab`)).toBe("This has 66 characters after 0x; a transaction id has 64: 2 are too many. Copy it again, all of it.");
    expect(pasteHint(`0x${id.slice(0, 39)}`)).toContain("39 characters after 0x; an address there has 40: one is missing");
  });
  it("says it of a Tron address and of a Bitcoin address that starts with bc1", () => {
    expect(pasteHint("THQKidZhdjyaemxCM4XEGmuAyiTEAmpaU")).toBe("This has 33 characters; a Tron address has 34: one is missing. Copy it again, all of it.");
    expect(pasteHint("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5md")).toContain("This has 41 characters; a Bitcoin address that starts like this has 42: one is missing.");
    expect(pasteHint("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdqq")).toContain("one is too many");
    const long = "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr";
    expect(long.length).toBe(62);
    expect(pasteHint(long)).toBeNull();
    expect(pasteHint(long.slice(0, 61))).toContain("has 62: one is missing");
    for (const s of ["Tuesday", "bc1", "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfN"]) expect(pasteHint(s)).toBeNull();
  });
  it("knows the shortened form", () => {
    for (const s of ["0d73217d…f193ca", "0d73217d...f193ca", "0x9Ab3..", "TQnu…2gf"]) expect(pasteHint(s)).toContain("shortened form");
  });
  it("names the characters an id never has", () => {
    expect(pasteHint(`o${id.slice(1)}`)).toContain("“o”");
  });
  it("says nothing of a whole id, an address or words", () => {
    for (const s of [id, `0x${id}`, `0x${id.slice(0, 40)}`, "THQKidZhdjyaemxCM4XEGmuAyiTEAmpaUE", "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq", "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", "hello", "", "example..com and more"])
      expect(pasteHint(s)).toBeNull();
  });
  it("is what the trace form says", () => {
    expect(toRequest({ ...fromParams(null), txid: id.slice(1) })).toMatchObject({ field: "txid", message: expect.stringContaining("63 characters") });
  });
});
