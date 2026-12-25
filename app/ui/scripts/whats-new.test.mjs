import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import { compare, inventory, page } from "./whats-new.mjs";

const folders = [];
afterEach(() => folders.splice(0).forEach((f) => rmSync(f, { recursive: true })));

/** A version of the program made of these files. */
function version(files) {
  const root = mkdtempSync(join(tmpdir(), "whats-new-"));
  folders.push(root);
  for (const [path, text] of Object.entries({ "app/ui/src/App.tsx": "", ...files })) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return inventory(root);
}

const part = (parts, name) => parts.find((p) => p.part === name);
const names = (parts, name) => [...parts.find(([p]) => p === name)[2].keys()];

describe("what a version has", () => {
  it("reads the words on a button in every way they can come out", () => {
    const has = version({
      "app/ui/src/A.tsx": `export const A = (p) => <>
        <button onClick={p.go}>{p.busy ? "Tracing…" : "Trace"} it</button>
        <button aria-label="Close"><svg /></button>
        <a href="#x">Up to {p.n} steps{p.far && " further"}</a>
        <h2>The {\`ends\`}</h2>
        <button>{p.icon}</button></>;`,
    });
    expect(names(has, "Buttons, links and fields")).toEqual(["Tracing… it", "Trace it", "Close", "Up to … steps further", "Up to … steps"]);
    expect(names(has, "Headings")).toEqual(["The ends"]);
  });

  it("leaves the tests' own pages out", () => {
    const has = version({ "app/ui/src/A.test.tsx": "export const A = <button>Only a test</button>;" });
    expect(names(has, "Buttons, links and fields")).toEqual([]);
  });

  it("follows a shared entry to the hosts it names", () => {
    const has = version({
      "app/ui/src/lib/privacy.ts": `const NODE: HostUse = { host: "node.example", what: "a record" };
        const TWO: HostUse[] = [{ host: "one.example", what: "names" }, NODE];
        export const PRIVACY_ROWS: PrivacyRow[] = [{ area: "tron", action: "Lookups", hosts: [...TWO] }, { area: "bitcoin", action: "Lookups", hosts: [NODE] }];`,
    });
    expect(names(has, "Who is asked over the internet")).toEqual([
      "one.example (tron, Lookups)",
      "node.example (tron, Lookups)",
      "node.example (bitcoin, Lookups)",
    ]);
  });
});

describe("two versions", () => {
  const button = (text) => ({ "app/ui/src/A.tsx": `export const A = <button>${text}</button>;` });

  it("says a button that disappeared, also where nobody wrote it down", () => {
    const parts = compare(version({}), version(button("Forget my data")));
    expect(part(parts, "Buttons, links and fields").gone).toEqual(["Forget my data (`A.tsx`)"]);
    expect(part(parts, "The changelog's lines").new).toEqual([]);
  });

  it("does not take a button in another file for a new one", () => {
    const moved = { "app/ui/src/B.tsx": "export const B = <button>Trace</button>;" };
    const buttons = part(compare(version(moved), version(button("Trace"))), "Buttons, links and fields");
    expect([buttons.gone, buttons.new]).toEqual([[], []]);
  });

  it("says a changed threshold and a changed permission", () => {
    const made = (steps, csp) =>
      version({
        "app/ui/src/lib/rules.json": JSON.stringify({ rules: [{ id: "far", name: "Too far", detects: "d", limits: "l", thresholds: [`${steps} steps`] }] }),
        "app/src-tauri/tauri.conf.json": JSON.stringify({ app: { security: { csp } } }),
      });
    const parts = compare(made(9, "connect-src *"), made(8, "connect-src ipc:"));
    expect(part(parts, "Rules a trace follows").changed).toEqual(["Too far (far): before “d 8 steps l”, now “d 9 steps l”"]);
    expect(part(parts, "What the app's window may do").changed).toEqual([
      "What a page may load: before “connect-src ipc:”, now “connect-src \\*”",
    ]);
  });

  it("counts what a list of labels gained and lost, under the list's own id", () => {
    const pack = (title, ...addresses) =>
      version({ "data/labels/ex-one.toml": `title = "${title}"\naddresses = [${addresses.map((a) => `"${a.repeat(30)}"`).join(", ")}]\n` });
    const labels = (now, before) => part(compare(now, before), "Labels").changed;
    expect(labels(pack("One, renamed", "a", "c", "d"), pack("One", "a", "b"))).toEqual([
      "ex-one: One, renamed, 3 addresses (before: One, 2 addresses): 2 added, 1 taken out",
    ]);
    expect(labels(pack("One", "a"), pack("One", "a"))).toEqual([]);
  });

  it("puts what is gone first, and names the parts where nothing changed", () => {
    const text = page("0.2.0", version(button("Go <b>on</b> *now*")), version(button("Stop")));
    expect(text.indexOf("**1 gone**")).toBeLessThan(text.indexOf("**1 new**"));
    expect(text).toContain("- Go on \\*now\\* (`A.tsx`)");
    expect(text).toContain("Nothing changed in: Pages, Views of a trace,");
  });
});

describe("this version", () => {
  const all = inventory(resolve(dirname(fileURLToPath(import.meta.url)), "../../.."));

  // A list that moved to another file would otherwise read as "nothing changed" for ever.
  it("has something in every part", () => {
    expect(all.filter(([, , has]) => has.size === 0).map(([name]) => name)).toEqual([]);
  });

  it("lists everything where there is no earlier one", () => {
    const text = page("0.1.0", all);
    expect(text).toContain("There is no earlier version to compare with");
    expect(text).toContain("## Pages (");
    expect(text).toContain("- btc trace \\-\\-verify".replaceAll("\\-", "-"));
  });
});
