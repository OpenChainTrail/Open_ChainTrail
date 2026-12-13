// Writes a report (`report.ts`) as one HTML file (ADR-0036 stage 5): the same blocks as the
// PDF (`pdf.ts`), in the same order, so the two say the same thing.
//
// The file stands alone: its styles are in it, it loads nothing and runs nothing (a
// Content-Security-Policy in the file forbids both, so it can be opened offline and filed as
// it is). Every piece of text is escaped before it is written: notes are the investigator's
// words and labels come from third parties, and neither may ever become markup.

import type { Block, ReportDoc, RouteStep, TextStyle } from "./report";

/** Text as HTML text: nothing in it can start a tag, an entity or an attribute. */
export function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
}

/** Nothing is fetched and nothing runs: only the file's own styles apply. */
export const HTML_POLICY = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";

// Print-like on screen and on paper; line breaks inside a text are kept (`pre-wrap`).
const STYLE = `
:root { color-scheme: light; }
* { box-sizing: border-box; }
body { margin: 0; background: #f3f3f5; color: #17171c; font: 15px/1.5 system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif; }
main { max-width: 980px; margin: 0 auto; padding: 32px 40px 24px; background: #fff; }
footer { max-width: 980px; margin: 0 auto; padding: 12px 40px 32px; background: #fff; color: #55555c; font-size: 12.5px; border-top: 1px solid #c7c7cc; }
h1 { font-size: 26px; line-height: 1.25; margin: 0 0 10px; }
h2 { font-size: 20px; margin: 30px 0 8px; padding-bottom: 4px; border-bottom: 1px solid #c7c7cc; }
h3 { font-size: 16.5px; margin: 22px 0 6px; }
h4 { font-size: 15px; margin: 16px 0 4px; }
p, li, dd, dt, td, th { white-space: pre-wrap; overflow-wrap: anywhere; }
p { margin: 0 0 8px; }
p.small { font-size: 13px; color: #55555c; }
p.bold { font-weight: 700; }
p.warn { font-weight: 700; color: #9e1c0d; border-left: 4px solid #9e1c0d; padding-left: 10px; }
.mono { font-family: ui-monospace, "SFMono-Regular", Menlo, Consolas, "Liberation Mono", monospace; font-size: 13px; }
dl { display: grid; grid-template-columns: minmax(120px, 24%) 1fr; gap: 3px 14px; margin: 0 0 10px; }
dt { color: #55555c; font-size: 13px; }
dd { margin: 0; }
ul { margin: 0 0 10px; padding-left: 22px; }
table { width: 100%; border-collapse: collapse; margin: 0 0 12px; table-layout: fixed; font-size: 13.5px; }
th, td { text-align: left; vertical-align: top; padding: 5px 7px; border-bottom: 1px solid #c7c7cc; }
th { background: #ebebef; font-size: 12.5px; }
th.right, td.right { text-align: right; }
aside { margin: 0 0 12px; padding: 9px 12px; background: #f7f2e0; border-left: 4px solid #99781f; }
aside p.note-title { font-size: 12.5px; font-weight: 700; color: #55555c; margin-bottom: 4px; }
aside p:last-child { margin-bottom: 0; }
table.bars td { border-bottom: 0; padding: 3px 7px; vertical-align: middle; }
table.bars td.label { font-weight: 700; }
table.bars td.share { font-weight: 700; text-align: right; }
table.bars td.detail { color: #55555c; font-size: 12.5px; }
figure.route { margin: 0 0 14px; }
figure.route figcaption { font-weight: 700; margin-bottom: 6px; }
figure.route svg { width: 100%; max-width: 760px; height: auto; display: block; }
hr.page { border: 0; border-top: 2px solid #c7c7cc; margin: 34px 0 0; }
@media (max-width: 640px) {
  main, footer { padding-left: 16px; padding-right: 16px; }
  dl { grid-template-columns: 1fr; gap: 0; }
  dd { margin-bottom: 6px; }
}
@page { size: A4; margin: 16mm 15mm 18mm; }
@media print {
  body { background: #fff; font-size: 10.5pt; }
  .mono { font-size: 8.5pt; }
  main, footer { max-width: none; padding-left: 0; padding-right: 0; }
  hr.page { break-after: page; visibility: hidden; margin: 0; }
  h2, h3, h4 { break-after: avoid; }
  tr, aside, li { break-inside: avoid; }
  thead { display: table-header-group; }
}
`;

const cls = (...names: (string | false | undefined)[]) => {
  const c = names.filter(Boolean).join(" ");
  return c ? ` class="${c}"` : "";
};

const styleClass = (s: TextStyle | undefined) => (s && s !== "normal" ? s : undefined);

function block(b: Block): string {
  switch (b.kind) {
    case "title":
      return `<h1>${escapeHtml(b.text)}</h1>`;
    case "heading": {
      // The title is the page's h1; the report's levels follow it.
      const h = `h${b.level + 1}`;
      return `<${h}>${escapeHtml(b.text)}</${h}>`;
    }
    case "text":
      return `<p${cls(styleClass(b.style))}>${escapeHtml(b.text)}</p>`;
    case "fields":
      return `<dl>\n${b.rows.map((r) => `<dt>${escapeHtml(r.label)}</dt><dd${cls(r.mono && "mono")}>${escapeHtml(r.value)}</dd>`).join("\n")}\n</dl>`;
    case "list":
      return `<ul${cls(b.mono && "mono")}>\n${b.items.map((i) => `<li>${escapeHtml(i)}</li>`).join("\n")}\n</ul>`;
    case "table": {
      const total = b.columns.reduce((s, c) => s + c.width, 0) || 1;
      const cols = b.columns.map((c) => `<col style="width:${((c.width / total) * 100).toFixed(2)}%">`).join("");
      const head = b.columns.map((c) => `<th scope="col"${cls(c.right && "right")}>${escapeHtml(c.title)}</th>`).join("");
      const rows = b.rows
        .map((r) => `<tr>${r.map((cell, i) => `<td${cls(b.columns[i]?.mono && "mono", b.columns[i]?.right && "right")}>${escapeHtml(cell)}</td>`).join("")}</tr>`)
        .join("\n");
      return `<table>\n<colgroup>${cols}</colgroup>\n<thead><tr>${head}</tr></thead>\n<tbody>\n${rows}\n</tbody>\n</table>`;
    }
    case "note":
      return `<aside>\n<p class="note-title">${escapeHtml(b.title)}</p>\n<p>${escapeHtml(b.text)}</p>\n</aside>`;
    case "bars":
      return barsHtml(b.rows);
    case "route":
      return routeSvg(b.title, b.steps, b.more);
    case "pagebreak":
      return `<hr class="page">`;
  }
}

/** Share bars as a table, each bar a small SVG (no script, nothing loaded). */
function barsHtml(rows: { label: string; share: string; permille: number; detail: string }[]): string {
  const row = (r: (typeof rows)[number]) => {
    const w = Math.max(r.permille > 0 ? 2 : 0, (Math.min(1000, r.permille) * 240) / 1000);
    const bar = `<svg viewBox="0 0 240 12" width="240" height="12" role="img" aria-label="${escapeHtml(r.share)}"><rect width="240" height="12" fill="#e5e7ef"/><rect width="${w.toFixed(1)}" height="12" fill="#335c9e"/></svg>`;
    return `<tr><td class="label">${escapeHtml(r.label)}</td><td>${bar}</td><td class="share">${escapeHtml(r.share)}</td><td class="detail">${escapeHtml(r.detail)}</td></tr>`;
  };
  return `<table class="bars">\n<colgroup><col style="width:24%"><col style="width:260px"><col style="width:10%"><col></colgroup>\n<tbody>\n${rows.map(row).join("\n")}\n</tbody>\n</table>`;
}

/** Text cut into lines of at most `n` characters, at spaces where it can. */
function lines(text: string, n: number): string[] {
  const out: string[] = [];
  let line = "";
  for (const word of text.split(" ")) {
    let w = word;
    while (w.length > n) {
      if (line) {
        out.push(line);
        line = "";
      }
      out.push(w.slice(0, n));
      w = w.slice(n);
    }
    if (!line) line = w;
    else if (line.length + 1 + w.length <= n) line += ` ${w}`;
    else {
      out.push(line);
      line = w;
    }
  }
  if (line) out.push(line);
  return out;
}

const ROUTE_STYLE =
  ".box{fill:#f7f7f9;stroke:#55555c;stroke-width:0.8}.name{font:700 12px system-ui,sans-serif;fill:#17171c}.addr{font:11px ui-monospace,Menlo,Consolas,monospace;fill:#55555c}.what{font:12px system-ui,sans-serif;fill:#17171c}.arrow{stroke:#17171c;stroke-width:1.5}.arrow.inferred{stroke:#55555c;stroke-width:1.2;stroke-dasharray:5 4}.head{fill:#17171c}.head.inferred{fill:#55555c}.gap{stroke:#55555c;stroke-dasharray:1 4}";

/** A route as an SVG of boxes and arrows, top to bottom; dashed where a step is not wholly an
 * on-chain fact. Every piece of text is escaped. */
function routeSvg(title: string, steps: RouteStep[], more: number): string {
  const W = 760;
  const boxW = 470;
  const ax = 30;
  const tx = ax + 18;
  const lh = 15;
  const parts: string[] = [];
  let y = 2;
  const text = (x: number, yy: number, s: string, cls: string) => `<text x="${x}" y="${yy}" class="${cls}">${escapeHtml(s)}</text>`;
  steps.forEach((step, i) => {
    const names = lines(step.point.name, 58);
    const addrs = step.point.address ? lines(step.point.address, 64) : [];
    const h = (names.length + addrs.length) * lh + 12;
    parts.push(`<rect x="1" y="${y}" width="${boxW}" height="${h}" rx="3" class="box"/>`);
    let ty = y + 6;
    for (const n of names) parts.push(text(9, (ty += lh) - 3, n, "name"));
    for (const a of addrs) parts.push(text(9, (ty += lh) - 3, a, "addr"));
    y += h;
    if (i === steps.length - 1) return;
    const link = step.link;
    if (!link) {
      parts.push(`<line x1="${ax}" y1="${y}" x2="${ax}" y2="${y + 22}" class="gap"/>`, text(tx, y + 15, "(the route goes on from another point)", "addr"));
      y += 22;
      return;
    }
    const first = lines(`${link.amount} · ${link.what} (${link.basis})`, 96);
    const second = lines(`${link.when} · transaction ${link.txid}`, 96);
    const ah = Math.max(34, (first.length + second.length) * lh + 10);
    const cls = link.inferred ? "arrow inferred" : "arrow";
    parts.push(
      `<line x1="${ax}" y1="${y}" x2="${ax}" y2="${y + ah - 6}" class="${cls}"/>`,
      `<path d="M ${ax - 4} ${y + ah - 7} L ${ax} ${y + ah} L ${ax + 4} ${y + ah - 7} Z" class="${link.inferred ? "head inferred" : "head"}"/>`,
    );
    let ly = y + (ah - (first.length + second.length) * lh) / 2;
    for (const l of first) parts.push(text(tx, (ly += lh) - 3, l, "what"));
    for (const l of second) parts.push(text(tx, (ly += lh) - 3, l, "addr"));
    y += ah;
  });
  const H = y + 2;
  const svg = `<svg viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-label="${escapeHtml(title)}"><style>${ROUTE_STYLE}</style>${parts.join("")}</svg>`;
  const tail = more > 0 ? `\n<p class="small">${more} more transfer${more === 1 ? "" : "s"} on this route: see the transfer table.</p>` : "";
  return `<figure class="route">\n<figcaption>${escapeHtml(title)}</figcaption>\n${svg}${tail}\n</figure>`;
}

/** The report as a complete HTML document. */
export function renderHtml(doc: ReportDoc): string {
  const made = doc.generatedAt.toISOString();
  return [
    "<!doctype html>",
    `<html lang="en">`,
    "<head>",
    `<meta charset="utf-8">`,
    `<meta http-equiv="Content-Security-Policy" content="${HTML_POLICY}">`,
    `<meta name="viewport" content="width=device-width, initial-scale=1">`,
    `<meta name="generator" content="ChainTrail${doc.appVersion ? ` ${escapeHtml(doc.appVersion)}` : ""}">`,
    `<meta name="date" content="${escapeHtml(made)}">`,
    `<title>${escapeHtml(doc.title)}</title>`,
    `<style>${STYLE}</style>`,
    "</head>",
    "<body>",
    "<main>",
    ...doc.blocks.map(block),
    "</main>",
    `<footer><p>${escapeHtml(doc.footer)}</p></footer>`,
    "</body>",
    "</html>",
    "",
  ].join("\n");
}
