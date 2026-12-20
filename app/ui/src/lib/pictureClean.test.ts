import { describe, expect, it } from "vitest";
import phoneJpg from "../../../../crates/ct-service/tests/fixtures/pictures/phone.jpg?inline";
import phoneClean from "../../../../crates/ct-service/tests/fixtures/pictures/phone.clean.jpg?inline";
import progressiveJpg from "../../../../crates/ct-service/tests/fixtures/pictures/progressive.jpg?inline";
import progressiveClean from "../../../../crates/ct-service/tests/fixtures/pictures/progressive.clean.jpg?inline";
import screenshotPng from "../../../../crates/ct-service/tests/fixtures/pictures/screenshot.png?inline";
import screenshotClean from "../../../../crates/ct-service/tests/fixtures/pictures/screenshot.clean.png?inline";
import plainJpg from "../../../../crates/ct-service/tests/fixtures/pictures/plain.jpg?inline";
import plainPng from "../../../../crates/ct-service/tests/fixtures/pictures/plain.png?inline";
import uprightJpg from "../../../../crates/ct-service/tests/fixtures/pictures/upright.jpg?inline";
import { cleanPicture, hiddenWords, orientationSegment } from "./pictureClean";
import { pictureHeader } from "./snips";

/** A fixture's bytes, from the data URL Vite gives for `?inline`. */
function bytes(dataUrl: string): Uint8Array {
  const b64 = dataUrl.slice(dataUrl.indexOf(",") + 1);
  return Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
}

function same(a: Uint8Array, b: Uint8Array): boolean {
  return a.length === b.length && a.every((x, i) => x === b[i]);
}

function has(b: Uint8Array, text: string | number[]): boolean {
  const n = typeof text === "string" ? [...text].map((c) => c.charCodeAt(0)) : text;
  outer: for (let i = 0; i + n.length <= b.length; i++) {
    for (let j = 0; j < n.length; j++) if (b[i + j] !== n[j]) continue outer;
    return true;
  }
  return false;
}

describe("taking out a picture's hidden details (ADR-0090)", () => {
  it("cleans each fixture to the same bytes as the service", () => {
    for (const [name, raw, clean, format, kinds] of [
      ["phone.jpg", phoneJpg, phoneClean, "jpeg", ["location", "camera", "author", "other"]],
      ["progressive.jpg", progressiveJpg, progressiveClean, "jpeg", ["location", "camera", "other"]],
      ["screenshot.png", screenshotPng, screenshotClean, "png", ["location", "camera", "author", "other"]],
    ] as const) {
      const c = cleanPicture(bytes(raw), format);
      expect(c, name).not.toBeNull();
      expect(c!.found, name).toEqual(kinds);
      expect(same(c!.bytes, bytes(clean)), `${name}: the service's clean file`).toBe(true);
      expect(cleanPicture(c!.bytes, format), `${name} cleaned twice`).toBeNull();
      expect(pictureHeader(c!.bytes)).toEqual(pictureHeader(bytes(raw)));
    }
  });

  it("keeps a picture without hidden details as it is, and a JPEG's orientation alone", () => {
    expect(cleanPicture(bytes(plainJpg), "jpeg")).toBeNull();
    expect(cleanPicture(bytes(plainPng), "png")).toBeNull();
    expect(cleanPicture(bytes(uprightJpg), "jpeg")).toBeNull();
    const c = cleanPicture(bytes(phoneJpg), "jpeg")!;
    expect(has(c.bytes, orientationSegment(6))).toBe(true);
    for (const gone of ["FixtureCam", "FixturePhone", "Fixture Artist", "GPS", "Fixture comment"]) {
      expect(has(bytes(phoneJpg), gone), gone).toBe(true);
      expect(has(c.bytes, gone), gone).toBe(false);
    }
  });

  it("never fails on a damaged file", () => {
    const jpeg = bytes(phoneJpg);
    const png = bytes(screenshotPng);
    for (const cut of [3, 10, 40, jpeg.length >> 1, jpeg.length - 1]) cleanPicture(jpeg.subarray(0, cut), "jpeg");
    for (const cut of [8, 12, 30, png.length >> 1, png.length - 1]) cleanPicture(png.subarray(0, cut), "png");
  });

  it("names what a file holds in words", () => {
    expect(hiddenWords(["location", "camera", "author", "other"])).toBe("where it was taken, the camera or phone, a name and other details");
    expect(hiddenWords(["other"])).toBe("details such as the time or the software");
    expect(hiddenWords(["location"])).toBe("where it was taken");
  });
});
