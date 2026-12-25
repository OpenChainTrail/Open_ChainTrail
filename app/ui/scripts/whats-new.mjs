// What is new, changed and gone between two versions of ChainTrail, read from the code of both and not from
// what somebody wrote about it. The owner reads it before a version goes out: a button that quietly
// disappeared, a host asked for the first time or a changed threshold stands here also when the changelog
// says nothing of it. The Release workflow puts it on the draft (ADR-0034, ADR-0136).
//
//   node scripts/whats-new.mjs <folder of the new version> [<folder of the old one>] [--title TEXT]
//
// Without an old version it lists everything the new one has. It sees what the code states as fixed words and
// lists; how something behaves is for the tests, the changelog and a person's eyes.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { pathToFileURL } from "node:url";
import { parse } from "@babel/parser";

const UI = "app/ui/src";

// ---- reading code ----

/** Every code file of a version's interface, parsed: the tests left out. */
function interfaceFiles(root) {
  const files = readdirSync(join(root, UI), { recursive: true, encoding: "utf8" })
    .map((f) => f.replaceAll("\\", "/"))
    .filter((f) => /\.tsx?$/.test(f) && !/\.(test|d)\.tsx?$/.test(f))
    .sort();
  return files.map((file) => ({ file, tree: parseCode(readFileSync(join(root, UI, file), "utf8"), file) }));
}

function parseCode(text, file) {
  return parse(text, { sourceType: "module", plugins: file.endsWith("x") ? ["typescript", "jsx"] : ["typescript"] }).program;
}

function* nodes(node) {
  if (!node || typeof node.type !== "string") return;
  yield node;
  for (const key of Object.keys(node)) {
    if (key === "loc" || key.endsWith("Comments")) continue;
    for (const child of [node[key]].flat()) if (child && typeof child === "object") yield* nodes(child);
  }
}

const tidy = (text) => text.replace(/\s+/g, " ").trim();

/** The fixed words an expression can show, one entry for each way it can come out; "…" where the program fills
 * something in. */
function wordings(node) {
  switch (node?.type) {
    case "StringLiteral":
      return [node.value];
    case "JSXText":
      return [node.value.replace(/\s+/g, " ")];
    case "TemplateLiteral": {
      const parts = node.quasis.flatMap((q, i) => (i < node.expressions.length ? [[q.value.cooked], wordings(node.expressions[i])] : [[q.value.cooked]]));
      return together(parts);
    }
    case "ConditionalExpression":
      return [...wordings(node.consequent), ...wordings(node.alternate)];
    case "LogicalExpression":
      return node.operator === "&&" ? [...wordings(node.right), ""] : [...wordings(node.left), ...wordings(node.right)];
    case "BinaryExpression":
      return node.operator === "+" ? together([wordings(node.left), wordings(node.right)]) : ["…"];
    case "JSXExpressionContainer":
    case "TSAsExpression":
    case "TSNonNullExpression":
      return wordings(node.expression);
    case "JSXEmptyExpression":
    case "NullLiteral":
      return [""];
    case "JSXFragment":
    case "JSXElement":
      return together(node.children.map(wordings));
    default:
      return ["…"];
  }
}

/** Every way the parts can be put together; past 24 ways, a part with several is filled in. */
function together(parts) {
  const ways = parts.reduce((n, p) => n * new Set(p).size, 1);
  return parts.reduce(
    (made, part) => {
      const next = ways > 24 && part.length > 1 ? ["…"] : [...new Set(part)];
      return made.flatMap((m) => next.map((p) => m + p));
    },
    [""],
  );
}

/** Whether a wording says anything by itself. */
const says = (text) => /\p{L}{2}/u.test(text.replaceAll("…", ""));

const PRESSED = new Set(["button", "summary", "a", "label", "option"]);
const HEADINGS = new Set(["h1", "h2", "h3", "h4", "legend"]);

/** The buttons, links, fields and headings of the pages, and the names in menus and lists. */
function screenWords(files) {
  const pressed = new Map();
  const headings = new Map();
  const names = new Map();
  const reports = new Map();
  const put = (into, texts, file) => {
    for (const text of texts.map(tidy)) if (says(text) && !into.has(text)) into.set(text, { value: "", at: file });
  };
  for (const { file, tree } of files) {
    for (const node of nodes(tree)) {
      if (node.type === "JSXElement") {
        const tag = node.openingElement.name.name;
        if (PRESSED.has(tag)) put(pressed, wordings(node), file);
        if (HEADINGS.has(tag)) put(headings, wordings(node), file);
        for (const a of node.openingElement.attributes) {
          if (a.type === "JSXAttribute" && ["aria-label", "placeholder"].includes(a.name.name)) put(pressed, wordings(a.value), file);
        }
      } else if (node.type === "ObjectExpression") {
        const own = fields(node);
        if (own.label) put(names, wordings(own.label), file);
        if (own.kind?.value === "heading" && own.text) put(reports, wordings(own.text), file);
      }
    }
  }
  return { pressed, headings, names, reports };
}

const fields = (object) =>
  Object.fromEntries(object.properties.filter((p) => p.type === "ObjectProperty").map((p) => [p.key.name ?? p.key.value, p.value]));

/** The strings a type of fixed words lists: `type BoardView = "story" | …`, or the `page` of each kind of link. */
function typeWords(files, file, name, member) {
  const found = new Map();
  for (const node of nodes(files.find((f) => f.file === file)?.tree)) {
    if (node.type !== "TSTypeAliasDeclaration" || node.id.name !== name) continue;
    for (const inside of nodes(node.typeAnnotation)) {
      if (member) {
        if (inside.type === "TSPropertySignature" && inside.key.name === member) {
          found.set(inside.typeAnnotation.typeAnnotation.literal.value, { value: "" });
        }
      } else if (inside.type === "TSLiteralType") found.set(inside.literal.value, { value: "" });
    }
  }
  return found;
}

/** The objects of a constant, by their name: `const SHORTCUTS = [ … ]`. */
function constant(files, file, name) {
  for (const node of nodes(files.find((f) => f.file === file)?.tree)) {
    if (node.type === "VariableDeclarator" && node.id.name === name) return node.init;
  }
  return null;
}

/** Who is asked: a line for each host, area and action. */
function hosts(files) {
  const file = "lib/privacy.ts";
  const found = new Map();
  const shared = new Map();
  for (const node of nodes(files.find((f) => f.file === file)?.tree)) {
    if (node.type === "VariableDeclarator" && node.init) shared.set(node.id.name, node.init);
  }
  const words = (node) => (node?.type === "Identifier" && shared.has(node.name) ? words(shared.get(node.name)) : wordings(node).join(" / "));
  const uses = (node) => {
    if (node?.type === "Identifier") return uses(shared.get(node.name));
    if (node?.type === "SpreadElement") return uses(node.argument);
    if (node?.type === "ArrayExpression") return node.elements.flatMap(uses);
    return node?.type === "ObjectExpression" ? [fields(node)] : [];
  };
  for (const row of uses(constant(files, file, "PRIVACY_ROWS"))) {
    for (const use of uses(row.hosts)) {
      found.set(`${words(use.host)} (${words(row.area)}, ${words(row.action)})`, { value: words(use.what) });
    }
  }
  return found;
}

function shortcuts(files) {
  const found = new Map();
  for (const node of nodes(constant(files, "lib/shortcuts.ts", "SHORTCUTS"))) {
    if (node.type !== "ObjectExpression" || !fields(node).does) continue;
    const { keys, does } = fields(node);
    const ways = keys.elements.map((way) => way.elements.map((k) => k.value).join("+")).join(" or ");
    found.set(`${ways}: ${wordings(does)[0]}`, { value: "" });
  }
  return found;
}

function glossary(files) {
  const found = new Map();
  for (const node of nodes(files.find((f) => f.file === "lib/glossary.ts")?.tree)) {
    if (node.type !== "ObjectExpression") continue;
    const { term, short } = fields(node);
    if (term && short) found.set(wordings(term).join(" / "), { value: wordings(short).join(" / ") });
  }
  return found;
}

// ---- reading the other lists ----

const read = (root, path) => (existsSync(join(root, path)) ? readFileSync(join(root, path), "utf8") : "");
const readJson = (root, path) => JSON.parse(read(root, path) || "{}");

/** What the pages ask of the program behind them (`serve.rs`, which the contract test keeps equal to the app's own list). */
function commands(root) {
  const found = [...read(root, "crates/ct-cli/src/serve.rs").matchAll(/^ {8}"([a-z_]+)" =>/gm)];
  return new Map(found.map((m) => [m[1], { value: "" }]));
}

const kebab = (name) => name.replace(/(?<=[a-z0-9])(?=[A-Z])/g, "-").toLowerCase();

/** The command line's commands and options. */
function commandLine(root) {
  const found = new Map();
  let group = null;
  let command = null;
  let flag = false;
  for (const line of read(root, "crates/ct-cli/src/main.rs").split("\n")) {
    const opened = /^enum (\w*)Command \{/.exec(line);
    if (opened) [group, command] = [kebab(opened[1]), null];
    else if (line === "}") group = null;
    if (group === null) continue;
    const named = /^ {4}([A-Z]\w*)/.exec(line);
    if (named) {
      command = [group === "account" ? "eth|tron|arb|op|base" : group, kebab(named[1])].filter(Boolean).join(" ");
      found.set(command, { value: "" });
    }
    if (/#\[arg\(.*long/.test(line)) flag = true;
    const option = /^ {8}(\w+): /.exec(line);
    if (option && command) {
      if (flag) found.set(`${command} --${option[1].replaceAll("_", "-")}`, { value: "" });
      flag = false;
    }
  }
  return found;
}

function rules(root) {
  const list = readJson(root, "app/ui/src/lib/rules.json").rules ?? [];
  return new Map(list.map((r) => [`${r.name} (${r.id})`, { value: [r.detects, ...r.thresholds, r.limits].join(" ") }]));
}

function errorRates(root) {
  const list = readJson(root, "app/ui/src/lib/errorRates.json").rows ?? [];
  return new Map(list.map((r) => [r.id, { value: `${r.errors} wrong of ${r.decided}` }]));
}

/** Label packs with the number of addresses each lists, its address sets counted by what they state. */
function labels(root) {
  const folder = join(root, "data/labels");
  const packs = existsSync(folder) ? readdirSync(folder).filter((f) => f.endsWith(".toml")).sort() : [];
  return new Map(
    packs.map((file) => {
      const text = readFileSync(join(folder, file), "utf8");
      const sets = [...text.matchAll(/^count = (\d+)$/gm)].reduce((n, m) => n + Number(m[1]), 0);
      const listed = new Set([...text.matchAll(/"([A-Za-z0-9]{26,90})"/g)].map((m) => m[1]).filter((a) => !/^(0[23])?[0-9a-f]{64}$/.test(a)));
      const title = /^title = "(.*)"$/m.exec(text)?.[1] ?? file;
      return [file.replace(".toml", ""), { value: `${title}, ${listed.size + sets} addresses`, text, listed }];
    }),
  );
}

/** What the app's own window may do on the computer. */
function permissions(root) {
  const folder = join(root, "app/src-tauri/capabilities");
  const found = new Map();
  for (const file of existsSync(folder) ? readdirSync(folder).sort() : []) {
    for (const p of JSON.parse(readFileSync(join(folder, file), "utf8")).permissions) {
      found.set(typeof p === "string" ? p : p.identifier, { value: typeof p === "string" ? "" : JSON.stringify(p) });
    }
  }
  const csp = readJson(root, "app/src-tauri/tauri.conf.json").app?.security?.csp;
  if (csp) found.set("What a page may load", { value: csp });
  return found;
}

/** The libraries built in, with their versions. */
function libraries(root) {
  const found = new Map();
  for (const lock of ["Cargo.lock", "app/src-tauri/Cargo.lock"]) {
    for (const m of read(root, lock).matchAll(/^name = "(.+)"\nversion = "(.+)"\nsource/gm)) add(m[1], m[2]);
  }
  for (const [path, p] of Object.entries(readJson(root, "app/ui/package-lock.json").packages ?? {})) {
    if (path && !p.dev && !p.devOptional && !p.optional) add(path.split("node_modules/").at(-1), p.version);
  }
  function add(name, version) {
    const had = found.get(name)?.value.split(", ") ?? [];
    found.set(name, { value: [...new Set([...had, version])].sort().join(", ") });
  }
  return found;
}

function changelog(root) {
  const found = new Map();
  for (const m of read(root, "CHANGELOG.md").matchAll(/^- (.+(?:\n {2}.+)*)/gm)) found.set(tidy(m[1]), { value: "" });
  return found;
}

/** Everything a version has, part by part: [heading, what the part is, {name: {value}}]. */
export function inventory(root) {
  const files = interfaceFiles(root);
  const screen = screenWords(files);
  return [
    ["Pages", "", typeWords(files, "lib/route.ts", "Route", "page")],
    ["Views of a trace", "", typeWords(files, "lib/boardView.ts", "BoardView")],
    ["Buttons, links and fields", "The words on them. A button whose words changed is one gone and one new.", screen.pressed],
    ["Headings", "", screen.headings],
    ["Names in menus, lists and tables", "", screen.names],
    ["Headings in reports", "", screen.reports],
    ["Who is asked over the internet", "Every host, for which chain and why.", hosts(files)],
    ["What the app's window may do", "", permissions(root)],
    ["Rules a trace follows", "With their thresholds.", rules(root)],
    ["Measured error rates", "", errorRates(root)],
    ["Labels", "Lists of named addresses.", labels(root)],
    ["Keyboard shortcuts", "", shortcuts(files)],
    ["Glossary", "", glossary(files)],
    ["Command line", "", commandLine(root)],
    ["Commands between the pages and the program", "", commands(root)],
    ["Libraries built in", "", libraries(root)],
    ["The changelog's lines", "What was written down about the changes.", changelog(root)],
  ];
}

// ---- the two compared ----

export function compare(now, before) {
  return now.map(([part, about, has], i) => {
    const had = before[i][2];
    const names = (from, other) => [...from.keys()].filter((name) => !other.has(name));
    const changed = [...has.keys()].filter((n) => had.has(n) && (has.get(n).text ?? has.get(n).value) !== (had.get(n).text ?? had.get(n).value));
    return {
      part,
      about,
      gone: names(had, has).map((n) => line(n, had.get(n))),
      new: names(has, had).map((n) => line(n, has.get(n))),
      changed: changed.map((n) => `${shown(n)}: ${difference(had.get(n), has.get(n))}`),
    };
  });
}

function difference(had, has) {
  if (!has.listed) return `before “${shown(had.value)}”, now “${shown(has.value)}”`;
  const [came, went] = [has.listed.difference(had.listed).size, had.listed.difference(has.listed).size];
  const lists = [came && `${came} added`, went && `${went} taken out`].filter(Boolean).join(", ");
  return `${shown(has.value)}${has.value === had.value ? "" : ` (before: ${shown(had.value)})`}: ${lists || "no address listed one by one came or went; its names, notes, dates or sets changed"}`;
}

/** Text of the program as text in a page of Markdown. */
const shown = (text) => text.replace(/[\\`*_<>[\]#|]/g, "\\$&");
const line = (name, { value, at }) => shown(name) + (value ? `: ${shown(value)}` : "") + (at ? ` (\`${at}\`)` : "");
const count = (n, words) => `${n} ${words}`;
const listed = (title, lines) => (lines.length ? [`**${title}**`, "", ...lines.map((l) => `- ${l}`), ""] : []);

export function page(title, now, before) {
  const out = [`# ${title}`, "", "Made by a program from the code itself (`app/ui/scripts/whats-new.mjs`), not from what was written about it.", ""];
  if (!before) {
    out.push("There is no earlier version to compare with, so this is everything this version has.", "");
    for (const [part, about, has] of now) {
      out.push(`## ${part} (${has.size})`, "", ...(about ? [about, ""] : []), ...[...has].map(([n, v]) => `- ${line(n, v)}`), "");
    }
    return `${out.join("\n").trimEnd()}\n`;
  }
  const parts = compare(now, before);
  out.push("| | Gone | Changed | New |", "|---|---|---|---|");
  for (const p of parts) out.push(`| ${p.part} | ${p.gone.length || "–"} | ${p.changed.length || "–"} | ${p.new.length || "–"} |`);
  out.push("");
  const same = parts.filter((p) => p.gone.length + p.changed.length + p.new.length === 0);
  for (const p of parts.filter((x) => !same.includes(x))) {
    out.push(`## ${p.part}`, "", ...(p.about ? [p.about, ""] : []));
    out.push(...listed(count(p.gone.length, "gone"), p.gone), ...listed(count(p.changed.length, "changed"), p.changed), ...listed(count(p.new.length, "new"), p.new));
  }
  if (same.length) out.push(`Nothing changed in: ${same.map((p) => p.part).join(", ")}.`);
  return `${out.join("\n").trimEnd()}\n`;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const args = process.argv.slice(2);
  const at = args.indexOf("--title");
  const title = at < 0 ? "What is new, changed and gone" : args.splice(at, 2)[1];
  const [now, before] = args;
  if (!now) {
    console.error(`usage: node ${relative(process.cwd(), process.argv[1])} <new version> [<old version>] [--title TEXT]`);
    process.exit(2);
  }
  process.stdout.write(page(title, inventory(now), before && inventory(before)));
}
