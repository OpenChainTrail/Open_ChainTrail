import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import bridge from "../../fixtures/eth_trace_bridge.json";
import { HTML_POLICY, escapeHtml, renderHtml } from "./html";
import { type Block, type ReportDoc, traceReport } from "./report";
import { requestEntries } from "./reportEntries";
import { paperReport } from "./reportPaper";

const when = new Date(1_764_100_000_000);
const doc = (blocks: Block[], title = "Case report: Test"): ReportDoc => ({ title, footer: "OpenChainTrail · footer", generatedAt: when, appVersion: null, blocks });

/** Every piece of text a block prints, in order. */
function texts(blocks: Block[]): string[] {
  return blocks.flatMap((b) => {
    switch (b.kind) {
      case "lead":
        return [b.made, b.report, ...b.facts.flatMap((x) => [x.label, x.value, x.more]), ...b.notes];
      case "split":
        return b.rows.flatMap((r) => [r.name, ...(r.chip ? [r.chip] : []), r.what, r.when, r.share, r.amount]).filter(Boolean);
      case "next":
        return [b.bold, b.text].filter(Boolean);
      case "strip":
        return b.points.flatMap((x, i) => [x.name, x.note, b.links[i]?.over ?? "", b.links[i]?.under ?? ""]).filter(Boolean);
      case "pay":
        return [b.n, b.title, b.figure, ...b.rows.flatMap((r) => [r.label, r.value]), b.note].filter(Boolean);
      case "lines":
        return [...b.columns.map((c) => c.title), ...b.rows.flat()];
      case "ask":
        return [b.question, b.text, ...b.rows.flatMap((r) => [r.label, r.value]), ...b.asks];
      case "title":
      case "heading":
      case "text":
        return [b.text];
      case "cover":
        return [b.title, b.subtitle, ...b.meta.flatMap((m) => [m.label, m.value])];
      case "stats":
        return b.items.flatMap((x) => [x.label, x.value, x.detail]);
      case "callout":
        return [b.text];
      case "fields":
        return b.rows.flatMap((r) => [r.label, r.value]);
      case "list":
        return b.items;
      case "table":
        // Each row an entry of its own.
        if (b.entries) return texts(requestEntries(b.rows));
        // A cell whose first line is its name is written as the name and what is under it.
        return [...b.columns.map((c) => c.title), ...b.rows.flatMap((r) => r.flatMap((cell, i) => (b.columns[i]?.strong ? cell.split(/\n([\s\S]*)/).filter(Boolean) : [cell])))];
      case "place":
        // One like the place before it is a line: that place has its name.
        if (b.compact) return [b.n, b.address ?? "", b.meta, b.figure];
        return [b.n, b.title, b.figure, b.address ?? "", b.meta, ...b.lines.flatMap((l) => [`${l.label}:`, l.text])];
      case "answer":
        return [b.text, b.figure ?? "", ...b.rows.flatMap((r) => [r.name, r.share, [r.amount, r.detail].filter(Boolean).join("; ")])];
      case "points":
        return b.items.flatMap((x) => [x.line, x.text]);
      case "note":
        return [b.title, b.text];
      case "bars":
        return b.rows.flatMap((r) => [r.label, r.share, r.detail]);
      case "route":
        // The time and transaction line wraps inside the picture; the transfer table has both whole.
        return [b.title, ...b.steps.flatMap((s) => [s.point.name, s.point.address ?? "", ...(s.link ? [s.link.amount, s.link.what] : [])])];
      case "graph":
        return [b.title, ...b.picture.lines.flatMap((l) => l.label.split("\n")), ...b.picture.points.flatMap((x) => x.lines), ...b.picture.kinds.map((k) => k.name), ...b.caption];
      case "image":
        return [b.title, ...b.caption];
      case "contents":
        return b.items.map((x) => x.text);
      case "pagebreak":
        return [];
    }
  });
}

/** The text between tags, with entities read back (what a browser shows). */
function shown(html: string): string {
  return html
    .replace(/<style>[\s\S]*?<\/style>/, "")
    .replace(/<[^>]+>/g, "\u0000")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, "&");
}

/** Every tag of the document (text is escaped, so each "<…>" is one). */
function tags(html: string): string[] {
  return html.replace(/<style>[\s\S]*?<\/style>/, "<style></style>").match(/<[^>]*>/g) ?? [];
}

/** The only tags the report is written with, attributes included. */
const TAG =
  /^<(!doctype html|html lang="en"|meta (charset|http-equiv|name)="[^"<>]*"( content="[^"<>]*")?|col style="width:[0-9.]+%"|hr class="page"|\/?(html|head|title|style|body|main|footer|h[1-4]|dl|dt|ul|li|table|colgroup|thead|tbody|tr|aside|header|div|strong|span)|section class="place( compact)?"|\/section|br|h[2-4]( class="look[34]")? id="part-[0-9]+"|h2 class="look3"|header class="cover"|div class="(band|frame)"|ul class="key"|dl class="meta"|ul class="stats"|figure class="(graph|route)"|li style="border-top-color:#[0-9a-f]{6}"|span class="(label|value|detail|more|n|mono|what)"|strong class="figure"|p( class="(head|answer|figure|small|bold|warn|note-title|kicker|subtitle|callout (neutral|good|caution|bad|info))")?|dd( class="mono")?|ul class="mono"|th scope="col"( class="right")?|td( class="(mono|right|mono right)")?|\/(p|dd|th|td))>$/;

/** The pictures' tags: SVG shapes and text, the figure around them and the bars' table. */
const PICTURE_TAG = /^<\/?(svg|g|rect|circle|text|line|path|figure|figcaption|table|td|dd|col|header|section|ol|ul|li|p|div|span)( [a-zA-Z0-9-]+="[^"<>]*")*\/?>$/;

describe("the HTML report", () => {
  const reports: [string, ReportDoc][] = [
    ["a Bitcoin trace", traceReport(forward as unknown as TraceView, { traceNote: "Checked with the victim.", caseTitle: "A case" }, when)],
    ["an Ethereum trace with bridge records", traceReport(bridge as unknown as AccountTraceView, {}, when)],
    ["a report on one trace", paperReport(forward as unknown as TraceView, { traceNote: "Checked with the victim.", caseTitle: "A case" }, when)],
    ["a report on one trace with bridges", paperReport(bridge as unknown as AccountTraceView, {}, when)],
  ];

  it.each(reports)("says everything the report says, in the same order: %s", (_, report) => {
    const html = renderHtml(report);
    const text = shown(html);
    let at = 0;
    for (const want of texts(report.blocks)) {
      const found = text.indexOf(want, at);
      expect(found, want.slice(0, 60)).toBeGreaterThanOrEqual(at);
      at = found + want.length;
    }
    // And the line the PDF prints under every page.
    expect(text.indexOf(report.footer)).toBeGreaterThan(at - 1);
  });

  it.each(reports)("is one well-formed document with a heading for every heading: %s", (_, report) => {
    const html = renderHtml(report);
    expect(html.startsWith("<!doctype html>\n<html lang=\"en\">")).toBe(true);
    expect(html.trimEnd().endsWith("</html>")).toBe(true);
    const count = (re: RegExp) => html.match(re)?.length ?? 0;
    const of = (kind: Block["kind"]) => report.blocks.filter((b) => b.kind === kind).length;
    expect(count(/<h1>/g)).toBe(of("title") + of("cover") + of("lead"));
    // A graph's title is a heading too; each has the id the contents list points to, once.
    expect(count(/<h[234](?: class="look[34]")? id="part-\d+">/g)).toBe(of("heading") + of("graph"));
    // No heading skips a level (axe "heading-order"): each is at most one under the one before.
    let last = 1;
    for (const m of html.matchAll(/<h([1-6])[ >]/g)) {
      const level = Number(m[1]);
      expect(level, html.slice(m.index, m.index + 80)).toBeLessThanOrEqual(last + 1);
      last = level;
    }
    expect(new Set(html.match(/id="part-\d+"/g)).size).toBe(of("heading") + of("graph"));
    expect(count(/<table>/g)).toBe(report.blocks.filter((b) => b.kind === "table" && !b.entries).length);
    expect(count(/<table class="lines">/g)).toBe(of("lines"));
    expect(count(/<aside>/g)).toBe(of("note"));
    expect(count(/<dl>/g)).toBe(of("fields") + of("pay") + of("lead"));
    expect(count(/<hr class="page">/g)).toBe(of("pagebreak"));
    // Every tag that opens closes.
    for (const tag of ["html", "head", "body", "main", "footer", "table", "thead", "tbody", "tr", "td", "th", "dl", "dt", "dd", "ul", "li", "aside", "p", "h1", "h2", "h3", "h4", "title", "style"])
      expect(count(new RegExp(`<${tag}[ >]`, "g")), tag).toBe(count(new RegExp(`</${tag}>`, "g")));
    expect(html).toContain(`<title>${escapeHtml(report.title)}</title>`);
  });

  it("writes headings one level under the title, and keeps the table's columns", () => {
    const html = renderHtml(
      doc([
        { kind: "title", text: "T" },
        { kind: "heading", level: 1, text: "One" },
        { kind: "heading", level: 2, text: "Two" },
        { kind: "heading", level: 3, text: "Three" },
        { kind: "text", text: "plain" },
        { kind: "text", text: "careful", style: "warn" },
        { kind: "text", text: "fine print", style: "small" },
        {
          kind: "table",
          columns: [
            { title: "Id", width: 0.25, mono: true },
            { title: "Amount", width: 0.75, right: true },
          ],
          rows: [["abc", "1.5 BTC"]],
        },
        { kind: "list", items: ["a", "b"], mono: true },
        { kind: "fields", rows: [{ label: "Address", value: "bc1q", mono: true }] },
        { kind: "pagebreak" },
      ]),
    );
    expect(html).toContain("<h1>T</h1>\n<h2 id=\"part-0\">One</h2>\n<h3 id=\"part-1\">Two</h3>\n<h4 id=\"part-2\">Three</h4>\n<p>plain</p>\n<p class=\"warn\">careful</p>\n<p class=\"small\">fine print</p>");
    expect(html).toContain('<colgroup><col style="width:25.00%"><col style="width:75.00%"></colgroup>');
    expect(html).toContain('<thead><tr><th scope="col">Id</th><th scope="col" class="right">Amount</th></tr></thead>');
    expect(html).toContain('<tr><td class="mono">abc</td><td class="right">1.5 BTC</td></tr>');
    expect(html).toContain('<ul class="mono">\n<li>a</li>\n<li>b</li>\n</ul>');
    expect(html).toContain('<dt>Address</dt><dd class="mono">bc1q</dd>');
  });

  it("never lets a note, a label or a title become markup", () => {
    const hostile = `</p><script>alert(1)</script><img src=x onerror="alert(2)"> & 'quoted' <a href="javascript:alert(3)">x</a>`;
    const html = renderHtml(
      doc(
        [
          { kind: "title", text: hostile },
          { kind: "heading", level: 2, text: hostile },
          { kind: "text", text: hostile },
          { kind: "note", title: hostile, text: hostile },
          { kind: "list", items: [hostile] },
          { kind: "fields", rows: [{ label: hostile, value: hostile }] },
          { kind: "table", columns: [{ title: hostile, width: 1 }], rows: [[hostile]] },
        ],
        hostile,
      ),
    );
    // Shown as written, everywhere it was put...
    expect(shown(html).split(hostile).length - 1).toBe(11);
    // ...and nowhere as a tag or an attribute: the document has only its own tags.
    for (const t of tags(html)) expect(t).toMatch(TAG);
    expect(html).not.toMatch(/<script|<img|<a[\s>]/i);
    expect(html.match(/&lt;script&gt;alert\(1\)&lt;\/script&gt;/g)).toHaveLength(11);
    expect(escapeHtml(`<&>"'`)).toBe("&lt;&amp;&gt;&quot;&#39;");
  });

  it("loads nothing and runs nothing", () => {
    const html = renderHtml(reports[0]![1]);
    expect(html).toContain(`<meta http-equiv="Content-Security-Policy" content="${HTML_POLICY}">`);
    expect(HTML_POLICY).toContain("default-src 'none'");
    expect(HTML_POLICY).not.toMatch(/script-src|https?:|\*/);
    // No script, no link out, no image, no font or other file: only the tags above, and
    // styles that fetch nothing.
    for (const report of reports) for (const t of tags(renderHtml(report[1]))) expect(t).toMatch(TAG.test(t) ? TAG : PICTURE_TAG);
    // The pictures (share bars, routes) are inline SVG: shapes and text, no link, no event.
    for (const report of reports) for (const t of tags(renderHtml(report[1]))) expect(t).not.toMatch(/ (on[a-z]+|href|xlink:href|src)=/i);
    const style = /<style>([\s\S]*?)<\/style>/.exec(html)![1]!;
    expect(style).not.toMatch(/url\(|@import|expression\(|https?:/i);
  });

  it("keeps line breaks, and marks page breaks for print", () => {
    const html = renderHtml(doc([{ kind: "note", title: "Investigator's note", text: "first line\nsecond line" }, { kind: "pagebreak" }]));
    expect(html).toContain("<p>first line\nsecond line</p>");
    expect(html).toMatch(/white-space: pre-wrap/);
    expect(html).toMatch(/hr\.page \{ break-after: page;/);
    expect(html).toMatch(/@page \{ size: A4;/);
  });
});

describe("pictures and the contents list (ADR-0058)", () => {
  const hostile = `"><script>alert(1)</script>`;
  const png = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]);
  const html = renderHtml(
    doc([
      { kind: "cover", title: hostile, subtitle: hostile, meta: [{ label: hostile, value: hostile }] },
      { kind: "stats", items: [{ label: hostile, value: hostile, detail: hostile, accent: `red" onload="x` }] },
      { kind: "callout", tone: "info", text: hostile },
      { kind: "heading", level: 1, text: "One" },
      { kind: "contents", items: [{ text: hostile, level: 1, ordinal: 0 }] },
      { kind: "image", title: hostile, png, width: 4, height: 2, caption: [hostile] },
    ]),
  );

  it("writes a picture into the file itself and links only inside the page", () => {
    expect(html).toContain('src="data:image/png;base64,iVBORw0KGgo="');
    expect(html.match(/ src="/g)).toHaveLength(1);
    expect(html.match(/ href="[^"]*"/g)).toEqual([' href="#part-0"']);
    expect(html).toContain('<h2 id="part-0">One</h2>');
    expect(HTML_POLICY).toContain("img-src data:");
    expect(HTML_POLICY).not.toMatch(/https?:|\*/);
  });

  it("escapes every text of the new blocks, and takes a colour only as a colour", () => {
    expect(html).not.toMatch(/<script|onload/);
    expect(html).toContain('<li style="border-top-color:#5c6b78">');
    expect(html.match(/&lt;script&gt;/g)).toHaveLength(12);
  });

  it("draws a trace's graph as shapes and text, with every word of it", () => {
    const report = traceReport(forward as unknown as TraceView, {}, when);
    const graph = report.blocks.find((b) => b.kind === "graph");
    if (!graph || graph.kind !== "graph") throw new Error("no graph");
    const out = renderHtml(report);
    expect(out).toContain(`<svg class="picture" viewBox="0 0 ${graph.picture.width} ${graph.picture.height}"`);
    expect(out.match(/<svg class="picture"[\s\S]*?<\/svg>/)![0]).not.toMatch(/<(script|a|image|foreignObject|use)\b| on[a-z]+=|href/);
  });
});
