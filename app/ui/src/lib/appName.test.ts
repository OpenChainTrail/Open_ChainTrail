import { expect, it } from "vitest";
import page from "../../index.html?raw";

const sources = {
  ...import.meta.glob(["../**/*.{ts,tsx}", "../**/*.json", "!./appName.test.ts"], { query: "?raw", import: "default", eager: true }),
  ...import.meta.glob(["../../../../crates/*/src/**/*.rs", "../../../src-tauri/src/**/*.rs"], { query: "?raw", import: "default", eager: true }),
  ...import.meta.glob("../../../../data/labels/*.toml", { query: "?raw", import: "default", eager: true }),
  "index.html": page,
} as Record<string, string>;

// The owner's rule of 2026-12-26: wherever a person reads the app's name it is "OpenChainTrail". Comments may use the short name.
it("the name a person reads is OpenChainTrail everywhere", () => {
  expect(Object.keys(sources).length).toBeGreaterThan(300);
  const short = Object.entries(sources).flatMap(([file, source]) =>
    source
      .split("\n")
      .filter((l) => /(?<![A-Za-z_])(ChainTrail|CHAINTRAIL)(?![A-Za-z_])/.test(l) && !/^\s*(\/\/|\/?\*|#|\{\/\*)/.test(l))
      .map((l) => `${file}: ${l.trim().slice(0, 120)}`),
  );
  expect(short).toEqual([]);
});
