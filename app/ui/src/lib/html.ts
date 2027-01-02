// Writes a report (`report.ts`) as one HTML file (ADR-0036 stage 5): the same blocks as the
// PDF (`pdf.ts`), in the same order, so the two say the same thing.
//
// The file stands alone: its styles are in it, it loads nothing and runs nothing (a
// Content-Security-Policy in the file forbids both, so it can be opened offline and filed as
// it is). Every piece of text is escaped before it is written: notes are the investigator's
// words and labels come from third parties, and neither may ever become markup.

import type { Block, ReportDoc, RouteStep, TextStyle } from "./report";
import { requestEntries } from "./reportEntries";
import { GRAPH_FONT, type GraphPicture, amountGap, amountLines } from "./reportGraph";
import { BAR_COLOURS, type BarTone, ROUTE, TONES } from "./reportStyle";

/** Text as HTML text: nothing in it can start a tag, an entity or an attribute. */
export function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
}

/** Nothing is fetched and nothing runs: only the file's own styles apply. */
export const HTML_POLICY = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'";

// Print-like on screen and on paper; line breaks inside a text are kept (`pre-wrap`).
const STYLE = `
:root { color-scheme: light; --ink: #14283a; --muted: #5c6b78; --trail: #2d6e8e; --amber: #b5700f; --rule: #cfd8de; --surface: #f4f7f9; }
* { box-sizing: border-box; }
body { margin: 0; background: #e9eef1; color: var(--ink); font: 15px/1.55 "Atkinson Hyperlegible Next", system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif; }
main { max-width: 1000px; margin: 0 auto; padding: 0 44px 28px; background: #fff; }
footer { max-width: 1000px; margin: 0 auto; padding: 12px 44px 32px; background: #fff; color: var(--muted); font-size: 12.5px; border-top: 1px solid var(--rule); }
header.cover { margin: 0 -44px 22px; }
header.cover .band { background: var(--ink); color: #fff; padding: 34px 44px 26px; border-bottom: 4px solid var(--trail); }
header.cover .kicker { margin: 0 0 4px; font-size: 12px; font-weight: 700; letter-spacing: 0.14em; color: #f0a73c; }
header.cover h1 { margin: 0 0 8px; padding: 0; border: 0; font-size: 34px; color: #fff; }
header.cover .subtitle { margin: 0; color: #dce5ec; font-size: 15px; }
header.cover dl.meta { display: flex; flex-wrap: wrap; gap: 0; margin: 0; padding: 12px 44px; background: var(--surface); border-bottom: 1px solid var(--rule); }
header.cover dl.meta div { flex: 1 1 150px; padding-right: 14px; }
header.cover dl.meta dt { font-size: 10.5px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); }
header.cover dl.meta dd { margin: 0; font-weight: 700; font-size: 13.5px; }
h1 { font-size: 28px; line-height: 1.2; margin: 0 0 12px; padding-top: 30px; }
h2 { font-size: 21px; margin: 38px 0 12px; padding-bottom: 6px; border-bottom: 1px solid var(--rule); background: linear-gradient(var(--trail), var(--trail)) left bottom / 64px 3px no-repeat; }
h3, h2.look3 { font-size: 17px; margin: 30px 0 10px; padding-bottom: 4px; color: var(--trail); border-bottom: 1px solid var(--rule); background: none; }
h4, h3.look4 { font-size: 15px; margin: 18px 0 6px; color: inherit; border: 0; padding: 0; }
p, li, dd, dt, td, th { white-space: pre-wrap; overflow-wrap: anywhere; }
p { margin: 0 0 9px; }
p.small { font-size: 13px; color: var(--muted); }
p.bold { font-weight: 700; }
p.warn { font-weight: 700; color: #8f2a23; background: #fbeceb; border-left: 5px solid #b4372f; padding: 10px 14px; }
p.callout { font-weight: 700; font-size: 16.5px; line-height: 1.45; padding: 12px 16px; margin-bottom: 14px; border-left: 5px solid; }
.mono { font-family: "Atkinson Hyperlegible Mono", ui-monospace, "SFMono-Regular", Menlo, Consolas, "Liberation Mono", monospace; font-size: 13px; }
dl { display: grid; grid-template-columns: minmax(120px, 24%) 1fr; margin: 0 0 12px; }
dl > dt { color: var(--muted); font-size: 13px; font-weight: 700; padding: 4px 14px 4px 0; border-bottom: 1px solid #e6ebee; }
dl > dd { margin: 0; padding: 4px 0; border-bottom: 1px solid #e6ebee; }
ul { margin: 0 0 10px; padding-left: 22px; }
ul li::marker { color: var(--trail); }
table { width: 100%; border-collapse: collapse; margin: 0 0 14px; table-layout: fixed; font-size: 13.5px; }
th, td { text-align: left; vertical-align: top; padding: 6px 8px; border-bottom: 1px solid var(--rule); }
th { overflow-wrap: break-word; background: var(--ink); color: #fff; font-size: 12.5px; }
tbody tr:nth-child(even) td { background: #f6f8fa; }
th.right, td.right { text-align: right; }
td .more { display: block; color: var(--muted); font-size: 12.5px; }
aside { margin: 0 0 12px; padding: 9px 14px; background: #f7e7cc; border-left: 5px solid var(--amber); }
aside p.note-title { font-size: 12.5px; font-weight: 700; color: #8f5a0b; margin-bottom: 4px; }
aside p:last-child { margin-bottom: 0; }
p.answer { font-size: 23px; font-weight: 700; line-height: 1.3; margin: 18px 0 2px; }
p.figure { color: var(--muted); font-size: 16px; margin: 0 0 12px; }
section.place { border-bottom: 1px solid var(--rule); padding: 10px 0; }
section.place.compact { padding: 3px 0; }
section.place p { margin: 0 0 3px; font-size: 14px; }
section.place p.small { font-size: 12.5px; }
section.place p.small .mono { color: var(--ink); }
section.place p.head { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 2px 16px; }
section.place .n { display: inline-block; min-width: 1.6em; font-weight: 700; color: #4338ca; }
section.place .figure { white-space: nowrap; }
section.place .what { color: var(--muted); }
ul.stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 12px; list-style: none; margin: 0 0 18px; padding: 0; }
ul.stats li { border: 1px solid var(--rule); border-top: 4px solid; padding: 10px 12px; white-space: normal; }
ul.stats .label { display: block; font-size: 10.5px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); }
ul.stats .value { display: block; font-size: 22px; font-weight: 700; line-height: 1.25; margin: 2px 0; }
ul.stats .detail { display: block; font-size: 12.5px; color: var(--muted); }
svg.strip { display: block; width: 100%; height: 16px; margin: 0 0 10px; }
table.bars td, table.bars tbody tr:nth-child(even) td { border-bottom: 0; padding: 3px 7px; vertical-align: middle; background: none; }
table.bars td.label { font-weight: 700; }
table.bars td.share { font-weight: 700; text-align: right; }
table.bars td.detail { color: var(--muted); font-size: 12.5px; }
figure { margin: 0 0 16px; }
figure figcaption { font-weight: 700; margin-bottom: 6px; }
figure.route svg { width: 100%; max-width: 760px; height: auto; display: block; }
figure.graph .frame { border: 1px solid var(--rule); padding: 10px; }
figure.graph svg.picture { width: 100%; height: auto; display: block; }
figure.graph ul.key { display: flex; flex-wrap: wrap; gap: 4px 18px; list-style: none; margin: 8px 0 0; padding: 8px 0 0; border-top: 1px solid var(--rule); font-size: 12.5px; color: var(--muted); }
figure.graph ul.key li { display: flex; align-items: center; gap: 6px; white-space: normal; }
figure.graph p.small, figure.scene p.small { margin-top: 6px; }
figure.scene img { display: block; width: 100%; height: auto; }
nav.contents ol { list-style: none; margin: 0 0 14px; padding: 0; }
nav.contents li { padding: 3px 0; border-bottom: 1px dotted var(--rule); white-space: normal; }
nav.contents li.sub { padding-left: 18px; }
nav.contents li.top { font-weight: 700; }
nav.contents a { color: var(--ink); text-decoration: none; }
nav.contents a:hover, nav.contents a:focus { text-decoration: underline; }
header.lead { padding-top: 30px; margin-bottom: 26px; }
header.lead .brand { display: flex; justify-content: space-between; align-items: center; font-weight: 700; margin-bottom: 22px; }
header.lead .brand > span { display: flex; align-items: center; gap: 10px; }
header.lead .brand .made { color: var(--muted); font-weight: 400; }
header.lead h1 { font-size: 28px; line-height: 1.2; padding: 0; margin: 0 0 14px; }
header.lead dl { display: flex; gap: 24px; border: solid var(--rule); border-width: 1px 0; margin: 0 0 14px; padding: 14px 0; }
header.lead dl div { flex: 1; min-width: 0; }
header.lead dt { color: var(--muted); font-size: 13.5px; }
header.lead dd { margin: 0; line-height: 1.3; overflow-wrap: anywhere; }
header.lead dd strong { display: block; font-size: 19px; }
header.lead dd.bad strong { color: #b4372f; }
header.lead dd span { color: var(--muted); font-size: 14px; }
figure.split { display: flex; margin-bottom: 20px; }
figure.split svg { flex: none; }
figure.split svg text { font: 12px "Atkinson Hyperlegible Next", system-ui, sans-serif; text-anchor: middle; fill: #5c6b78; }
figure.split svg text.amount { font-size: 14px; font-weight: 700; fill: #14283a; }
figure.split ul { flex: 1; list-style: none; margin: 0; padding-left: 14px; }
figure.split li { height: 92px; display: flex; justify-content: space-between; align-items: center; gap: 12px; border-bottom: 1px solid #e4eaee; white-space: normal; line-height: 1.3; overflow: hidden; }
figure.split li:last-child { border: 0; }
figure.split .name { font-size: 18px; font-weight: 700; }
.more { display: block; color: var(--muted); font-size: 13.5px; }
.chip { font-size: 12px; font-weight: 700; border-radius: 20px; padding: 2px 9px; background: #e8f1f5; color: #1f5470; }
.chip.possibly { background: #f7e7cc; color: #8f5a0b; }
figure.split .figure { text-align: right; white-space: nowrap; }
figure.split .figure strong { display: block; font-size: 22px; }
figure.split .figure span { color: var(--muted); font-weight: 700; }
p.next { background: #eceafa; border-radius: 12px; padding: 16px 20px; font-size: 17px; }
ol.strip { display: flex; list-style: none; margin: 14px 0 20px; padding: 0; text-align: center; }
ol.strip li { white-space: normal; }
ol.strip li.point { flex: 0 1 130px; display: flex; flex-direction: column; align-items: center; line-height: 1.3; }
ol.strip li.move { flex: 1 1 60px; display: flex; flex-direction: column; min-width: 0; font-size: 13.5px; margin-top: -8px; }
section.pay { border-top: 1px solid #e4eaee; padding: 10px 0; }
section.pay p { margin: 0 0 3px; }
section.pay p.head { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 2px 16px; }
section.pay .n { display: inline-block; min-width: 1.6em; font-weight: 700; color: var(--trail); }
section.pay dl { grid-template-columns: 100px 1fr; margin: 0 0 0 1.6em; }
section.pay dl > dt, section.pay dl > dd { border: 0; padding: 1px 0; font-weight: 400; }
section.pay p.small { margin-left: 1.6em; }
table.lines th { background: none; color: var(--muted); font-weight: 400; }
table.lines tbody tr:nth-child(even) td { background: none; }
table.lines th, table.lines td { border-bottom: 1px solid #e4eaee; padding: 4px 8px 4px 0; }
table.lines td.right { font-weight: 700; }
section.ask { background: var(--surface); border-radius: 12px; padding: 14px 18px; margin: 26px 0 14px; }
section.ask p { margin: 0 0 4px; }
section.ask ol { margin: 8px 0; padding-left: 22px; }
section.ask .question { font-size: 18px; font-weight: 700; }
hr.page { border: 0; border-top: 2px solid var(--rule); margin: 38px 0 0; }
@media (max-width: 640px) {
  main, footer { padding-left: 16px; padding-right: 16px; }
  header.cover { margin: 0 -16px 18px; }
  header.lead dl { flex-direction: column; gap: 12px; }
  figure.split svg { display: none; }
  figure.split ul { padding: 0; }
  figure.split li { height: auto; padding: 10px 0; }
  ol.strip { flex-direction: column; align-items: center; gap: 6px; }
  ol.strip li.point, ol.strip li.move { flex: none; }
  ol.strip li.move { margin: 0; }
  ol.strip li.move::before { content: "↓"; color: #4630c4; font-weight: 700; }
  ol.strip li.move svg { display: none; }
  header.cover .band, header.cover dl.meta { padding-left: 16px; padding-right: 16px; }
  dl { grid-template-columns: 1fr; }
  dl > dt { border-bottom: 0; padding-bottom: 0; }
}
@page { size: A4; margin: 16mm 15mm 18mm; }
@media print {
  body { background: #fff; font-size: 10.5pt; }
  .mono { font-size: 8.5pt; }
  main, footer { max-width: none; padding-left: 0; padding-right: 0; }
  header.cover { margin-left: 0; margin-right: 0; }
  header.cover .band, th, p.warn, p.callout, p.next, .chip, section.ask, aside, ul.stats li, svg { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
  hr.page { break-after: page; visibility: hidden; margin: 0; }
  h2, h3, h4 { break-after: avoid; }
  tr, aside, li, figure, section.place, section.pay, section.ask { break-inside: avoid; }
  thead { display: table-header-group; }
}
${(Object.keys(TONES) as (keyof typeof TONES)[]).map((t) => `p.callout.${t} { background: ${TONES[t].wash}; border-left-color: ${TONES[t].bar}; }`).join("\n")}
`;

const cls = (...names: (string | false | undefined)[]) => {
  const c = names.filter(Boolean).join(" ");
  return c ? ` class="${c}"` : "";
};

const styleClass = (s: TextStyle | undefined) => (s && s !== "normal" ? s : undefined);

/** A colour of the report's own list, never text from a trace. */
const hex = (colour: string) => (/^#[0-9a-f]{6}$/i.test(colour) ? colour : "#5c6b78");

/** A heading's element and its look. The report's levels sit one under the title (level 1 an
 * h2), and before the first level-1 heading (a report's opening) a level-2 heading is an h2 too,
 * looking as an h3 does: headings never skip a level (axe "heading-order"). */
type Heading = (level: 1 | 2 | 3) => { open: string; close: string };

function headings(): Heading {
  let top = false;
  return (level) => {
    if (level === 1) top = true;
    const tag = top ? level + 1 : Math.max(2, level);
    const look = level + 1;
    return { open: look === tag ? `<h${tag}` : `<h${tag} class="look${look}"`, close: `</h${tag}>` };
  };
}

function block(b: Block, next: () => number, h: Heading): string {
  switch (b.kind) {
    case "title":
      return `<h1>${escapeHtml(b.text)}</h1>`;
    case "lead":
      return leadHtml(b);
    case "split":
      return splitHtml(b);
    case "next":
      return `<p class="next"><strong>${escapeHtml(b.bold)}</strong> ${escapeHtml(b.text)}</p>`;
    case "strip":
      return stripHtml(b);
    case "pay":
      return `<section class="pay">\n<p class="head"><span><span class="n">${escapeHtml(b.n)}</span> <strong>${escapeHtml(b.title)}</strong></span> <strong>${escapeHtml(b.figure)}</strong></p>\n<dl>${b.rows.map((r) => `<dt>${escapeHtml(r.label)}</dt><dd class="mono">${escapeHtml(r.value)}</dd>`).join("")}</dl>${b.note ? `\n<p class="small">${escapeHtml(b.note)}</p>` : ""}\n</section>`;
    case "lines":
      return `<table class="lines">\n<colgroup>${b.columns.map((k) => `<col style="width:${(k.width * 100).toFixed(1)}%">`).join("")}</colgroup>\n<thead><tr>${b.columns.map((k) => `<th scope="col"${cls(k.right && "right")}>${escapeHtml(k.title)}</th>`).join("")}</tr></thead>\n<tbody>\n${b.rows.map((r) => `<tr>${r.map((x, i) => `<td${cls(b.columns[i]?.mono && "mono", b.columns[i]?.right && "right")}>${escapeHtml(x)}</td>`).join("")}</tr>`).join("\n")}\n</tbody>\n</table>`;
    case "ask":
      return `<section class="ask">\n<p class="question">${escapeHtml(b.question)}</p>\n<p class="small">${escapeHtml(b.text)}</p>\n<dl>\n${b.rows.map((r) => `<dt>${escapeHtml(r.label)}</dt><dd${cls(r.mono && "mono")}>${escapeHtml(r.value)}</dd>`).join("\n")}\n</dl>\n<ol>${b.asks.map((a) => `<li>${escapeHtml(a)}</li>`).join("")}</ol>\n</section>`;
    case "cover":
      return `<header class="cover">\n<div class="band">\n<p class="kicker">OpenChainTrail</p>\n<h1>${escapeHtml(b.title)}</h1>\n<p class="subtitle">${escapeHtml(b.subtitle)}</p>\n</div>\n<dl class="meta">\n${b.meta.map((m) => `<div><dt>${escapeHtml(m.label)}</dt><dd>${escapeHtml(m.value)}</dd></div>`).join("\n")}\n</dl>\n</header>`;
    case "heading": {
      // The title is the page's h1; the report's levels follow it. The id is the contents list's target.
      const x = h(b.level);
      return `${x.open} id="part-${next()}">${escapeHtml(b.text)}${x.close}`;
    }
    case "stats":
      return `<ul class="stats">\n${b.items.map((x) => `<li style="border-top-color:${hex(x.accent)}"><span class="label">${escapeHtml(x.label)}</span><span class="value">${escapeHtml(x.value)}</span><span class="detail">${escapeHtml(x.detail)}</span></li>`).join("\n")}\n</ul>`;
    case "callout":
      return `<p class="callout ${b.tone}">${escapeHtml(b.text)}</p>`;
    case "graph":
      return graphSvg(b.title, b.picture, b.caption, next(), h(2));
    case "image":
      return `<figure class="scene">\n<figcaption>${escapeHtml(b.title)}</figcaption>\n<img alt="${escapeHtml(b.title)}" width="${Math.round(b.width)}" height="${Math.round(b.height)}" src="data:${b.format === "jpeg" ? "image/jpeg" : "image/png"};base64,${base64(b.png)}">\n${b.caption.map((t) => `<p class="small">${escapeHtml(t)}</p>`).join("\n")}\n</figure>`;
    case "contents":
      return `<nav class="contents" aria-label="Contents">\n${h(2).open}>Contents${h(2).close}\n<ol>\n${b.items.map((x) => `<li class="${x.level === 1 ? "top" : "sub"}"><a href="#part-${x.ordinal}">${escapeHtml(x.text)}</a></li>`).join("\n")}\n</ol>\n</nav>`;
    case "text":
      return `<p${cls(styleClass(b.style))}>${escapeHtml(b.text)}</p>`;
    case "fields":
      return `<dl>\n${b.rows.map((r) => `<dt>${escapeHtml(r.label)}</dt><dd${cls(r.mono && "mono")}>${escapeHtml(r.value)}</dd>`).join("\n")}\n</dl>`;
    case "list":
      return `<ul${cls(b.mono && "mono")}>\n${b.items.map((i) => `<li>${escapeHtml(i)}</li>`).join("\n")}\n</ul>`;
    case "table": {
      if (b.entries) return requestEntries(b.rows).map((e) => block(e, next, h)).join("\n");
      // A column of small numbers is still as wide as its own title ("Step" broke after three letters).
      const all = b.columns.reduce((s, c) => s + c.width, 0) || 1;
      const widths = b.columns.map((c) => Math.max(c.width / all, 0.065));
      const total = widths.reduce((s, w) => s + w, 0);
      const cols = widths.map((w) => `<col style="width:${((w / total) * 100).toFixed(2)}%">`).join("");
      const head = b.columns.map((c) => `<th scope="col"${cls(c.right && "right")}>${escapeHtml(c.title)}</th>`).join("");
      const rows = b.rows
        .map((r) => `<tr>${r.map((cell, i) => `<td${cls(b.columns[i]?.mono && "mono", b.columns[i]?.right && "right")}>${b.columns[i]?.strong ? strongCell(cell) : escapeHtml(cell)}</td>`).join("")}</tr>`)
        .join("\n");
      return `<table>\n<colgroup>${cols}</colgroup>\n<thead><tr>${head}</tr></thead>\n<tbody>\n${rows}\n</tbody>\n</table>`;
    }
    case "place":
      if (b.compact)
        return `<section class="place compact"><p class="head"><span><span class="n">${escapeHtml(b.n)}</span> ${b.address ? `<span class="mono">${escapeHtml(b.address)}</span> ` : ""}<span class="what">${escapeHtml(b.meta)}</span></span> <strong class="figure">${escapeHtml(b.figure)}</strong></p></section>`;
      return `<section class="place">\n<p class="head"><span><span class="n">${escapeHtml(b.n)}</span> <strong>${escapeHtml(b.title)}</strong></span> <strong class="figure">${escapeHtml(b.figure)}</strong></p>\n<p class="small">${b.address ? `<span class="mono">${escapeHtml(b.address)}</span><br>` : ""}${escapeHtml(b.meta)}</p>\n${b.lines.map((l) => `<p><span class="what">${escapeHtml(l.label)}:</span> ${escapeHtml(l.text)}</p>`).join("\n")}\n</section>`;
    case "answer":
      return `<p class="answer">${escapeHtml(b.text)}</p>\n${b.figure ? `<p class="figure">${escapeHtml(b.figure)}</p>\n` : ""}${b.rows.length > 0 ? barsHtml(b.rows.map((r) => ({ label: r.name, share: r.share, permille: r.permille, detail: [r.amount, r.detail].filter(Boolean).join("; "), tone: r.tone }))) : ""}`;
    case "points":
      return `<ul>${b.items.map((x) => `<li><strong>${escapeHtml(x.line)}</strong>${x.text ? ` ${escapeHtml(x.text)}` : ""}</li>`).join("")}</ul>`;
    case "note":
      return `<aside>\n<p class="note-title">${escapeHtml(b.title)}</p>\n<p>${escapeHtml(b.text)}</p>\n</aside>`;
    case "bars":
      return barsHtml(b.rows);
    case "route":
      return routeSvg(b.title, b.steps, b.notes);
    case "pagebreak":
      return `<hr class="page">`;

  }
}

const MARK = `<svg class="mark" viewBox="0 0 54 24" width="54" height="24" aria-hidden="true"><path d="M5 6L26 18L47 11" fill="none" stroke="#7fa9c4" stroke-width="2"/><circle cx="5" cy="6" r="4.5" fill="#6ea8cf"/><circle cx="26" cy="18" r="4.5" fill="#6ea8cf"/><circle cx="47" cy="11" r="6" fill="#f0a03c"/></svg>`;

function leadHtml(b: Extract<Block, { kind: "lead" }>): string {
  return `<header class="lead">\n<p class="brand"><span>${MARK}OpenChainTrail</span> <span class="made">${escapeHtml(b.made)}</span></p>\n<h1>${escapeHtml(b.report)}</h1>\n<dl>${b.facts.map((f) => `<div><dt>${escapeHtml(f.label)}</dt><dd${f.bad ? ' class="bad"' : ""}><strong>${escapeHtml(f.value)}</strong><span>${escapeHtml(f.more)}</span></dd></div>`).join("")}</dl>${b.notes.map((n) => `\n<p>${escapeHtml(n)}</p>`).join("")}\n</header>`;
}

const pointSvg = (tone: BarTone, glyph: string | null) => `<circle r="17" fill="${BAR_COLOURS[tone]}"/>${glyph ? `<path d="${glyph}" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round"/>` : ""}`;
const DIAMOND = `<path d="M0-22L22 0L0 22L-22 0Z" fill="#14283a" stroke="${ROUTE}" stroke-width="3"/>`;

/** The payment and where its money went: the lines drawn, the words as a list beside them. */
function splitHtml(b: Extract<Block, { kind: "split" }>): string {
  const H = 92;
  const h = Math.max(H * b.rows.length, 130);
  const top = (h - H * b.rows.length) / 2;
  const mid = h / 2;
  const [sx, ex] = [62, 250];
  const parts: string[] = [];
  b.rows.forEach((r, i) => {
    const y = top + H * i + H / 2;
    const w = Math.max(1.5, (r.permille / 1000) * 13);
    const d = b.back ? `M${ex - 20} ${y}C${ex - 110} ${y} ${sx + 130} ${mid} ${sx + 30} ${mid}` : `M${sx + 22} ${mid}C${sx + 110} ${mid} ${ex - 130} ${y} ${ex - 27} ${y}`;
    parts.push(`<path d="${d}" fill="none" stroke="${BAR_COLOURS[r.tone]}" stroke-width="${w.toFixed(1)}" opacity="0.55"/>`);
    if (!b.back) parts.push(`<path d="M${ex - 30} ${(y - 7 - w / 3).toFixed(1)}L${ex - 18} ${y}L${ex - 30} ${(y + 7 + w / 3).toFixed(1)}Z" fill="${BAR_COLOURS[r.tone]}"/>`);
    parts.push(`<g transform="translate(${ex} ${y})">${pointSvg(r.tone, r.glyph)}</g>`);
  });
  if (b.back) parts.push(`<path d="M${sx + 38} ${mid - 10}L${sx + 22} ${mid}L${sx + 38} ${mid + 10}Z" fill="#4d6b7f"/>`);
  parts.push(`<g transform="translate(${sx} ${mid})">${DIAMOND}</g><text x="${sx}" y="${mid + 42}" class="amount">${escapeHtml(b.amount)}</text><text x="${sx}" y="${mid + 58}" class="word">${escapeHtml(b.word)}</text>`);
  const rows = b.rows.map(
    (r) =>
      `<li><div><span class="name">${escapeHtml(r.name)}</span>${r.chip ? ` <span class="chip${r.chip === "Possibly" ? " possibly" : ""}">${r.chip}</span>` : ""}${[r.what, r.when].filter(Boolean).map((x) => `<span class="more">${escapeHtml(x)}</span>`).join("")}</div><div class="figure"><strong>${escapeHtml(r.share)}</strong><span>${escapeHtml(r.amount)}</span></div></li>`,
  );
  return `<figure class="split">\n<svg viewBox="0 0 270 ${h}" width="270" height="${h}" role="img" aria-label="${escapeHtml(`${b.amount} ${b.word}`)}">${parts.join("")}</svg>\n<ul style="padding-top:${top}px">\n${rows.join("\n")}\n</ul>\n</figure>`;
}

/** The biggest route as a line of points. */
function stripHtml(b: Extract<Block, { kind: "strip" }>): string {
  const items = b.points.map((p, i) => {
    const l = b.links[i];
    const point = `<svg viewBox="-24 -24 48 48" width="44" height="44" aria-hidden="true">${p.kind === "start" ? DIAMOND : p.kind === "end" ? pointSvg(b.tone, b.glyph) : `<circle r="15" fill="#71899b"/>`}</svg>`;
    return `<li class="point">${point}<strong>${escapeHtml(p.name)}</strong>${p.note ? `<span class="more">${escapeHtml(p.note)}</span>` : ""}</li>${l ? `<li class="move${l.gap ? " gap" : ""}"><strong>${escapeHtml(l.over)}</strong><svg viewBox="0 0 120 16" preserveAspectRatio="none" width="100%" height="16" aria-hidden="true"><path d="M0 8H106" stroke="${ROUTE}" stroke-width="4"${l.gap ? ` stroke-dasharray="6 5"` : ""}/><path d="M104 0L120 8L104 16Z" fill="${ROUTE}"/></svg><span class="more">${escapeHtml(l.under)}</span></li>` : ""}`;
  });
  return `<ol class="strip">\n${items.join("\n")}\n</ol>`;
}

/** A cell whose first line is its name: bold, with the lines under it quieter. */
function strongCell(text: string): string {
  const cut = text.indexOf("\n");
  return cut < 0 ? `<strong>${escapeHtml(text)}</strong>` : `<strong>${escapeHtml(text.slice(0, cut))}</strong><span class="more">${escapeHtml(text.slice(cut + 1))}</span>`;
}

function base64(bytes: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(bin);
}

/** Share bars: one strip of all the shares, then a table, each bar a small SVG (no script,
 * nothing loaded). */
function barsHtml(rows: { label: string; share: string; permille: number; detail: string; tone?: BarTone }[]): string {
  const colour = (r: (typeof rows)[number]) => BAR_COLOURS[r.tone ?? "exchange"];
  const sum = rows.reduce((a, r) => a + Math.max(0, r.permille), 0);
  let x = 0;
  const strip =
    rows.length > 1 && sum > 0
      ? `<svg class="strip" viewBox="0 0 1000 16" preserveAspectRatio="none" role="img" aria-label="The shares below as one bar"><rect width="1000" height="16" fill="#e4eaee"/>${rows
          .map((r) => {
            const w = (Math.max(0, r.permille) * 1000) / Math.max(1000, sum);
            const rect = `<rect x="${x.toFixed(1)}" width="${Math.max(0, w - 1).toFixed(1)}" height="16" fill="${colour(r)}"/>`;
            x += w;
            return rect;
          })
          .join("")}</svg>\n`
      : "";
  const row = (r: (typeof rows)[number]) => {
    const w = Math.max(r.permille > 0 ? 2 : 0, (Math.min(1000, r.permille) * 240) / 1000);
    const bar = `<svg viewBox="0 0 240 12" width="240" height="12" role="img" aria-label="${escapeHtml(r.share)}"><rect width="240" height="12" fill="#e4eaee"/><rect width="${w.toFixed(1)}" height="12" fill="${colour(r)}"/></svg>`;
    return `<tr><td class="label">${escapeHtml(r.label)}</td><td>${bar}</td><td class="share">${escapeHtml(r.share)}</td><td class="detail">${escapeHtml(r.detail)}</td></tr>`;
  };
  return `${strip}<table class="bars">\n<colgroup><col style="width:24%"><col style="width:260px"><col style="width:10%"><col></colgroup>\n<tbody>\n${rows.map(row).join("\n")}\n</tbody>\n</table>`;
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

/** Said in a gap that carries no words of its own. */
const ROUTE_GAP = "(the route goes on from another point)";

const ROUTE_STYLE =
  ".box{fill:#f4f7f9;stroke:#cfd8de;stroke-width:1}.box.end{fill:#eceafa}.edge{fill:#2d6e8e}.edge.start{fill:#14283a}.edge.end{fill:#4338ca}.name{font:700 12px system-ui,sans-serif;fill:#14283a}.addr{font:11px ui-monospace,Menlo,Consolas,monospace;fill:#5c6b78}.what{font:700 12px system-ui,sans-serif;fill:#14283a}.arrow{stroke:#2d6e8e;stroke-width:1.8}.arrow.inferred{stroke:#5c6b78;stroke-width:1.2;stroke-dasharray:5 4}.head{fill:#2d6e8e}.head.inferred{fill:#5c6b78}.step{fill:#2d6e8e}.step.inferred{fill:#5c6b78}.n{font:700 11px system-ui,sans-serif;fill:#fff;text-anchor:middle}.gap{stroke:#5c6b78;stroke-dasharray:1 4}";

/** A route as an SVG of boxes and arrows, top to bottom; dashed where a step is not wholly an
 * on-chain fact. Every piece of text is escaped. */
function routeSvg(title: string, steps: RouteStep[], notes: string[]): string {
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
    const end = i === steps.length - 1 ? " end" : i === 0 ? " start" : "";
    parts.push(`<rect x="1" y="${y}" width="${boxW}" height="${h}" class="box${end === " end" ? end : ""}"/>`, `<rect x="1" y="${y}" width="4" height="${h}" class="edge${end}"/>`);
    let ty = y + 6;
    for (const n of names) parts.push(text(13, (ty += lh) - 3, n, "name"));
    for (const a of addrs) parts.push(text(13, (ty += lh) - 3, a, "addr"));
    y += h;
    if (i === steps.length - 1) return;
    const link = step.link;
    if (!link) {
      const said = lines(step.gap ?? ROUTE_GAP, 96);
      const gh = said.length * lh + 7;
      parts.push(`<line x1="${ax}" y1="${y}" x2="${ax}" y2="${y + gh}" class="gap"/>`);
      said.forEach((l, k) => parts.push(text(tx, y + 15 + k * lh, l, "addr")));
      y += gh;
      return;
    }
    const first = lines(`${link.amount} · ${link.what}${link.basis ? ` (${link.basis})` : ""}`, 96);
    const second = lines(`${link.when} · ${link.tx}`, 96);
    const ah = Math.max(34, (first.length + second.length) * lh + 10);
    const cls = link.inferred ? "arrow inferred" : "arrow";
    parts.push(
      `<line x1="${ax}" y1="${y}" x2="${ax}" y2="${y + ah - 6}" class="${cls}"/>`,
      `<path d="M ${ax - 4} ${y + ah - 7} L ${ax} ${y + ah} L ${ax + 4} ${y + ah - 7} Z" class="${link.inferred ? "head inferred" : "head"}"/>`,
    );
    parts.push(`<circle cx="${ax}" cy="${y + ah / 2 - 3}" r="9" class="step${link.inferred ? " inferred" : ""}"/>`, text(ax, y + ah / 2 + 1, String(link.n), "n"));
    let ly = y + (ah - (first.length + second.length) * lh) / 2;
    for (const l of first) parts.push(text(tx, (ly += lh) - 3, l, "what"));
    for (const l of second) parts.push(text(tx, (ly += lh) - 3, l, "addr"));
    y += ah;
  });
  const H = y + 2;
  const svg = `<svg viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-label="${escapeHtml(title)}"><style>${ROUTE_STYLE}</style>${parts.join("")}</svg>`;
  const tail = notes.map((n) => `\n<p class="small">${escapeHtml(n)}</p>`).join("");
  return `<figure class="route">\n<figcaption>${escapeHtml(title)}</figcaption>\n${svg}${tail}\n</figure>`;
}

/** The trace's graph as an SVG (ADR-0058): lines, arrowheads, amounts, then points and their
 * words. Every piece of text is escaped; paths and numbers are the picture's own. */
function graphSvg(title: string, p: GraphPicture, caption: string[], id: number, h: { open: string; close: string }): string {
  const n = (v: number) => (Math.round(v * 10) / 10).toString();
  const parts: string[] = [];
  for (const l of p.lines) {
    parts.push(
      `<path d="${l.path}" fill="none" stroke="${l.main ? ROUTE : "#2d6e8e"}" stroke-opacity="0.85" stroke-width="${n(l.width)}"${l.dash ? ` stroke-dasharray="${l.dash.join(" ")}"` : ""}/>`,
      `<path d="${l.head}" fill="${l.main ? ROUTE : "#2d6e8e"}"/>`,
    );
  }
  const size = GRAPH_FONT * 0.88;
  for (const l of p.lines) {
    if (!l.label) continue;
    const rows = amountLines(l.label);
    const w = Math.max(...rows.map((r) => r.length)) * size * 0.56 + 6;
    const over = ((rows.length - 1) * amountGap(size)) / 2;
    parts.push(
      `<rect x="${n(l.lx - w / 2)}" y="${n(l.ly - over - size * 0.7)}" width="${n(w)}" height="${n(size * 1.2 + 2 * over)}" fill="#fff"/>`,
      ...rows.map((r, k) => `<text x="${n(l.lx)}" y="${n(l.ly + size * 0.3 - over + k * amountGap(size))}" class="amount">${escapeHtml(r)}</text>`),
    );
  }
  for (const pt of p.points) {
    const colour = pt.colour;
    const at = `translate(${n(pt.x)} ${n(pt.y)})`;
    if (pt.ring) parts.push(`<path d="${pt.shape}" transform="${at} scale(${n(1 + 9 / pt.size)})" fill="none" stroke="#14283a" stroke-opacity="0.7" stroke-width="1" vector-effect="non-scaling-stroke"/>`);
    if (pt.outline === "double") parts.push(`<path d="${pt.shape}" transform="${at} scale(${n(1 + 7 / pt.size)})" fill="none" stroke="${colour}" stroke-width="1.1" vector-effect="non-scaling-stroke"/>`);
    const seed = pt.key === "seed";
    parts.push(
      `<path d="${pt.shape}" transform="${at}" fill="${colour}" fill-opacity="${pt.pale ? 0.3 : 1}" stroke="${seed ? ROUTE : pt.lead ? "#14283a" : colour}" stroke-width="${seed || pt.lead ? 2.4 : 1}"${pt.outline === "dashed" ? ` stroke-dasharray="4 3"` : pt.outline === "dotted" ? ` stroke-dasharray="1.2 2.4"` : ""}/>`,
    );
    if (pt.sign) parts.push(`<path d="${pt.sign}" transform="${at}" fill="none" stroke="${pt.pale ? colour : "#fff"}" stroke-width="${n(Math.max(1.6, pt.size / 12))}"/>`);
    pt.lines.forEach((t, k) => parts.push(`<text x="${n(pt.x)}" y="${n(pt.y + pt.size / 2 + 5 + (k + 1) * 14.5 - 3)}" class="${k === 0 ? "name" : "more"}">${escapeHtml(t)}</text>`));
  }
  // A style in an inline SVG applies to the whole page: every rule names this picture.
  const style = `svg.picture text{font:${GRAPH_FONT}px "Atkinson Hyperlegible Next",system-ui,sans-serif;fill:#14283a;text-anchor:middle}svg.picture text.name{font-weight:700}svg.picture text.amount{font-size:${n(size)}px}`;
  const svg = `<svg class="picture" viewBox="0 0 ${p.width} ${p.height}" role="img" aria-label="${escapeHtml(title)}"><style>${style}</style>${parts.join("")}</svg>`;
  const key = p.kinds
    .map((k) => `<li><svg viewBox="-7 -7 14 14" width="14" height="14" aria-hidden="true"><path d="${k.shape}" fill="${k.colour}"/>${k.sign ? `<path d="${k.sign}" fill="none" stroke="#fff"/>` : ""}</svg>${escapeHtml(k.name)}</li>`)
    .join("");
  return `${h.open} id="part-${id}">${escapeHtml(title)}${h.close}\n<figure class="graph">\n<div class="frame">\n${svg}\n<ul class="key">${key}</ul>\n</div>\n${caption.map((t) => `<p class="small">${escapeHtml(t)}</p>`).join("\n")}\n</figure>`;
}

/** The report as a complete HTML document. */
export function renderHtml(doc: ReportDoc): string {
  const made = doc.generatedAt.toISOString();
  // Headings are numbered as the PDF counts them (a graph's title is one).
  let part = 0;
  const next = () => part++;
  const h = headings();
  return [
    "<!doctype html>",
    `<html lang="en">`,
    "<head>",
    `<meta charset="utf-8">`,
    `<meta http-equiv="Content-Security-Policy" content="${HTML_POLICY}">`,
    `<meta name="viewport" content="width=device-width, initial-scale=1">`,
    `<meta name="generator" content="OpenChainTrail${doc.appVersion ? ` ${escapeHtml(doc.appVersion)}` : ""}">`,
    `<meta name="date" content="${escapeHtml(made)}">`,
    `<title>${escapeHtml(doc.title)}</title>`,
    `<style>${STYLE}</style>`,
    "</head>",
    "<body>",
    "<main>",
    ...doc.blocks.map((b) => block(b, next, h)),
    "</main>",
    `<footer><p>${escapeHtml(doc.footer)}</p></footer>`,
    "</body>",
    "</html>",
    "",
  ].join("\n");
}
