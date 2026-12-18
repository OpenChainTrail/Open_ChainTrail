// Lays out a report (`report.ts`) on A4 pages as a PDF (ADR-0014), with pdf-lib and the
// app's own typefaces (Atkinson Hyperlegible, SIL OFL 1.1) embedded.
//
// The typefaces come split by alphabet (Latin, Latin Extended), so every character is set in
// the first font that has it. A character neither has is never dropped: "→" and a few other
// symbols are written as ASCII ("->"), anything else as its code point ("U+4E2D"), and the
// report says so at its end. This module is loaded only when a PDF is made.

import fontkit from "@pdf-lib/fontkit";
import { type PDFFont, type PDFPage, PDFDocument, rgb } from "pdf-lib";
import type { Block, ReportDoc, RouteStep } from "./report";

/** The font files, as bytes: regular, bold and monospace, each in Latin and Latin Extended. */
export interface FontFiles {
  regular: [Uint8Array, Uint8Array];
  bold: [Uint8Array, Uint8Array];
  mono: [Uint8Array, Uint8Array];
}

type Face = "regular" | "bold" | "mono";

interface FontPair {
  fonts: PDFFont[];
  sets: Set<number>[];
}

interface Run {
  text: string;
  font: PDFFont;
  width: number;
  /** Characters in `text` written as U+ code points. */
  escaped: number;
}

interface Line {
  runs: Run[];
  width: number;
}

const A4: [number, number] = [595.28, 841.89];
const MARGIN = { left: 50, right: 50, top: 52, bottom: 64 };
const WIDTH = A4[0] - MARGIN.left - MARGIN.right;

const INK = rgb(0.09, 0.09, 0.11);
const MUTED = rgb(0.33, 0.33, 0.36);
const WARN = rgb(0.62, 0.11, 0.05);
const RULE = rgb(0.78, 0.78, 0.8);
const HEAD_BG = rgb(0.92, 0.92, 0.94);
const NOTE_BG = rgb(0.97, 0.95, 0.88);
const NOTE_BAR = rgb(0.6, 0.47, 0.12);
const BAR = rgb(0.2, 0.36, 0.62);
const BAR_TRACK = rgb(0.9, 0.91, 0.94);
const BOX_BG = rgb(0.97, 0.97, 0.98);

/** Symbols the typefaces lack, written in ASCII (the meaning stays exact). */
const SUBSTITUTES: Record<string, string> = {
  "→": "->",
  "←": "<-",
  "⇒": "=>",
  "≥": ">=",
  "≤": "<=",
  "≈": "~",
  "≠": "!=",
  "✓": "(ok)",
};

/** Sets text in the embedded fonts: runs per font, wrapping, and what had to be escaped. */
class Typesetter {
  /** Characters drawn as U+ code points, counted where lines are drawn (never while measuring). */
  escaped = 0;
  private widths = new Map<string, Run[]>();

  constructor(private faces: Record<Face, FontPair>) {}

  /** `text` as runs of one font each, at `size`. */
  runs(text: string, face: Face, size: number): Run[] {
    const key = `${face}|${size}|${text}`;
    const cached = this.widths.get(key);
    if (cached) return cached;
    const pair = this.faces[face];
    const out: Run[] = [];
    let current: { text: string; font: PDFFont; escaped: number } | null = null;
    const push = (s: string, font: PDFFont, escaped = 0) => {
      if (current && current.font === font) {
        current.text += s;
        current.escaped += escaped;
      } else {
        if (current) out.push({ ...current, width: current.font.widthOfTextAtSize(current.text, size) });
        current = { text: s, font, escaped };
      }
    };
    for (const ch of text) {
      const cp = ch.codePointAt(0) ?? 0;
      // Tabs and other control characters become spaces (they cannot be drawn).
      if (cp < 0x20 || cp === 0x7f) {
        push(" ", pair.fonts[0]!);
        continue;
      }
      const i = pair.sets.findIndex((s) => s.has(cp));
      if (i >= 0) {
        push(ch, pair.fonts[i]!);
        continue;
      }
      const sub = SUBSTITUTES[ch];
      if (sub) {
        push(sub, pair.fonts[0]!);
        continue;
      }
      push(`U+${cp.toString(16).toUpperCase().padStart(4, "0")}`, pair.fonts[0]!, 1);
    }
    const last = current as { text: string; font: PDFFont; escaped: number } | null;
    if (last) out.push({ ...last, width: last.font.widthOfTextAtSize(last.text, size) });
    this.widths.set(key, out);
    return out;
  }

  width(text: string, face: Face, size: number): number {
    return this.runs(text, face, size).reduce((a, r) => a + r.width, 0);
  }

  /** `text` wrapped to `max` points: line breaks kept, words kept whole where they fit,
   * longer ones (hashes, addresses) broken anywhere. */
  wrap(text: string, face: Face, size: number, max: number): Line[] {
    const lines: Line[] = [];
    for (const para of text.replace(/\r\n?/g, "\n").split("\n")) {
      let line: Run[] = [];
      let width = 0;
      // A line wrapped from the one before starts without the space it broke at; the first
      // line of a paragraph keeps any indentation.
      let continued = false;
      const flush = () => {
        lines.push({ runs: line, width });
        line = [];
        width = 0;
        continued = true;
      };
      const add = (s: string) => {
        const rs = this.runs(s, face, size);
        line.push(...rs);
        width += rs.reduce((a, r) => a + r.width, 0);
      };
      for (const token of para.split(/( +)/).filter((x) => x !== "")) {
        const w = this.width(token, face, size);
        const space = token.startsWith(" ");
        if (width + w <= max) {
          if (!(space && line.length === 0 && continued)) add(token);
          continue;
        }
        if (space) {
          flush();
          continue;
        }
        if (w <= max) {
          flush();
          add(token);
          continue;
        }
        // Longer than a whole line: break it where the line is full.
        let chunk = "";
        for (const ch of token) {
          if (width + this.width(chunk + ch, face, size) > max && (chunk || width > 0)) {
            if (chunk) add(chunk);
            flush();
            chunk = ch;
          } else chunk += ch;
        }
        if (chunk) add(chunk);
      }
      flush();
    }
    return lines;
  }
}

interface Style {
  face: Face;
  size: number;
  color: ReturnType<typeof rgb>;
}

const STYLES = {
  title: { face: "bold", size: 17, color: INK },
  h1: { face: "bold", size: 13.5, color: INK },
  h2: { face: "bold", size: 11, color: INK },
  h3: { face: "bold", size: 9.5, color: INK },
  normal: { face: "regular", size: 9.2, color: INK },
  bold: { face: "bold", size: 9.2, color: INK },
  small: { face: "regular", size: 8, color: MUTED },
  warn: { face: "bold", size: 9.2, color: WARN },
  label: { face: "bold", size: 8.2, color: MUTED },
  value: { face: "regular", size: 8.6, color: INK },
  valueMono: { face: "mono", size: 8, color: INK },
  cell: { face: "regular", size: 7.8, color: INK },
  cellMono: { face: "mono", size: 7.2, color: INK },
  cellHead: { face: "bold", size: 7.8, color: INK },
  noteTitle: { face: "bold", size: 7.8, color: NOTE_BAR },
  note: { face: "regular", size: 9.2, color: INK },
  footer: { face: "regular", size: 6.8, color: MUTED },
} satisfies Record<string, Style>;

const lineHeight = (s: Style) => s.size * 1.32;

/** Places blocks on pages, top to bottom. */
class Layout {
  pages: PDFPage[] = [];
  private page!: PDFPage;
  private y = 0;

  constructor(
    private pdf: PDFDocument,
    private type: Typesetter,
  ) {
    this.newPage();
  }

  private newPage() {
    this.page = this.pdf.addPage(A4);
    this.pages.push(this.page);
    this.y = A4[1] - MARGIN.top;
  }

  private atTop(): boolean {
    return this.y >= A4[1] - MARGIN.top - 0.01;
  }

  /** Room for `h` more points on this page, else a new page. */
  private ensure(h: number) {
    if (this.y - h < MARGIN.bottom && !this.atTop()) this.newPage();
  }

  private space(h: number) {
    if (!this.atTop()) this.y -= h;
  }

  private drawLine(line: Line, x: number, y: number, style: Style) {
    let cx = x;
    for (const r of line.runs) {
      this.type.escaped += r.escaped;
      if (r.text.trim()) this.page.drawText(r.text, { x: cx, y, size: style.size, font: r.font, color: style.color });
      cx += r.width;
    }
  }

  /** Wrapped text at `x`, `width` wide, line by line across pages. */
  private paragraph(text: string, style: Style, x = MARGIN.left, width = WIDTH) {
    const lh = lineHeight(style);
    for (const line of this.type.wrap(text, style.face, style.size, width)) {
      this.ensure(lh);
      this.y -= lh;
      this.drawLine(line, x, this.y + lh * 0.24, style);
    }
  }

  block(b: Block) {
    switch (b.kind) {
      case "title":
        this.paragraph(b.text, STYLES.title);
        this.y -= 6;
        return;
      case "heading": {
        const style = b.level === 1 ? STYLES.h1 : b.level === 2 ? STYLES.h2 : STYLES.h3;
        this.space(b.level === 1 ? 12 : b.level === 2 ? 10 : 6);
        // Keep a heading with the start of what follows it.
        this.ensure(lineHeight(style) * 2 + 36);
        this.paragraph(b.text, style);
        if (b.level === 1) {
          this.page.drawLine({
            start: { x: MARGIN.left, y: this.y - 2 },
            end: { x: MARGIN.left + WIDTH, y: this.y - 2 },
            thickness: 0.6,
            color: RULE,
          });
          this.y -= 5;
        } else this.y -= 2;
        return;
      }
      case "text":
        this.paragraph(b.text, STYLES[b.style ?? "normal"]);
        this.y -= 4;
        return;
      case "fields":
        this.fields(b.rows);
        this.y -= 4;
        return;
      case "list":
        for (const item of b.items) this.paragraph(`• ${item}`, b.mono ? STYLES.valueMono : STYLES.normal);
        this.y -= 4;
        return;
      case "table":
        this.table(b.columns, b.rows);
        this.y -= 6;
        return;
      case "note":
        this.note(b.title, b.text);
        this.y -= 6;
        return;
      case "bars":
        this.bars(b.rows);
        this.y -= 4;
        return;
      case "route":
        this.route(b.title, b.steps, b.more);
        this.y -= 6;
        return;
      case "pagebreak":
        if (!this.atTop()) this.newPage();
        return;
    }
  }

  /** One bar per outcome: its words, a bar as long as its share, the share, and its names. */
  private bars(rows: { label: string; share: string; permille: number; detail: string }[]) {
    const labelW = 150;
    const barW = 230;
    const gap = 8;
    const lh = lineHeight(STYLES.bold);
    for (const r of rows) {
      const labels = this.type.wrap(r.label, STYLES.bold.face, STYLES.bold.size, labelW);
      const details = r.detail ? this.type.wrap(r.detail, STYLES.small.face, STYLES.small.size, WIDTH - labelW - gap) : [];
      this.ensure(lh * labels.length + lineHeight(STYLES.small) * details.length + 4);
      this.y -= lh;
      const base = this.y + lh * 0.24;
      labels.forEach((l, k) => this.drawLine(l, MARGIN.left, base - k * lh, STYLES.bold));
      const bx = MARGIN.left + labelW + gap;
      this.page.drawRectangle({ x: bx, y: base - 1.5, width: barW, height: 9, color: BAR_TRACK });
      const w = Math.max(r.permille > 0 ? 1.5 : 0, (barW * Math.min(1000, r.permille)) / 1000);
      if (w > 0) this.page.drawRectangle({ x: bx, y: base - 1.5, width: w, height: 9, color: BAR });
      const share = this.type.wrap(r.share, STYLES.bold.face, STYLES.bold.size, WIDTH)[0];
      if (share) this.drawLine(share, bx + barW + gap, base, STYLES.bold);
      this.y -= lh * (labels.length - 1);
      for (const d of details) {
        this.y -= lineHeight(STYLES.small);
        this.drawLine(d, bx, this.y + lineHeight(STYLES.small) * 0.24, STYLES.small);
      }
      this.y -= 4;
    }
  }

  /** A route, top to bottom: a box per point, an arrow per transfer with its amount, what it
   * is, when and its transaction; dashed where the step is not wholly an on-chain fact. */
  private route(title: string, steps: RouteStep[], more: number) {
    const boxW = 300;
    const pad = 5;
    const arrowX = MARGIN.left + 22;
    const textX = arrowX + 14;
    const nameStyle = STYLES.cellHead;
    const addrStyle = STYLES.cellMono;
    this.ensure(lineHeight(STYLES.h3) * 2 + 40);
    this.paragraph(title, STYLES.h3);
    this.y -= 4;
    steps.forEach((step, i) => {
      const names = this.type.wrap(step.point.name, nameStyle.face, nameStyle.size, boxW - pad * 2);
      const addrs = step.point.address ? this.type.wrap(step.point.address, addrStyle.face, addrStyle.size, boxW - pad * 2) : [];
      const h = names.length * lineHeight(nameStyle) + addrs.length * lineHeight(addrStyle) + pad * 2;
      this.ensure(h);
      const top = this.y;
      this.page.drawRectangle({ x: MARGIN.left, y: top - h, width: boxW, height: h, color: BOX_BG, borderColor: MUTED, borderWidth: 0.7 });
      let y = top - pad;
      for (const l of names) {
        y -= lineHeight(nameStyle);
        this.drawLine(l, MARGIN.left + pad, y + lineHeight(nameStyle) * 0.26, nameStyle);
      }
      for (const l of addrs) {
        y -= lineHeight(addrStyle);
        this.drawLine(l, MARGIN.left + pad, y + lineHeight(addrStyle) * 0.26, { ...addrStyle, color: MUTED });
      }
      this.y = top - h;
      if (i === steps.length - 1) return;
      const link = step.link;
      if (!link) {
        // A gap: the next row starts from another point.
        const gapLines = this.type.wrap("(the route goes on from another point)", STYLES.small.face, STYLES.small.size, WIDTH - (textX - MARGIN.left));
        const gh = Math.max(18, gapLines.length * lineHeight(STYLES.small) + 6);
        this.ensure(gh + 30);
        this.page.drawLine({ start: { x: arrowX, y: this.y }, end: { x: arrowX, y: this.y - gh }, thickness: 0.8, color: MUTED, dashArray: [1, 3] });
        gapLines.forEach((l, k) => this.drawLine(l, textX, this.y - 4 - (k + 1) * lineHeight(STYLES.small) + 2, STYLES.small));
        this.y -= gh;
        return;
      }
      const width = WIDTH - (textX - MARGIN.left);
      const first = this.type.wrap(`${link.amount} · ${link.what} (${link.basis})`, STYLES.cell.face, STYLES.cell.size, width);
      const second = this.type.wrap(`${link.when} · ${link.tx}`, STYLES.cellMono.face, STYLES.cellMono.size, width);
      const th = first.length * lineHeight(STYLES.cell) + second.length * lineHeight(STYLES.cellMono);
      const ah = Math.max(30, th + 10);
      this.ensure(ah + 30);
      const from = this.y;
      const tip = from - ah;
      const color = link.inferred ? MUTED : INK;
      this.page.drawLine({
        start: { x: arrowX, y: from },
        end: { x: arrowX, y: tip + 5 },
        thickness: link.inferred ? 1 : 1.3,
        color,
        ...(link.inferred ? { dashArray: [4, 3] } : {}),
      });
      this.page.drawSvgPath("M -3.5 -6 L 0 0 L 3.5 -6 Z", { x: arrowX, y: tip, color, borderWidth: 0 });
      let ty = from - (ah - th) / 2;
      for (const l of first) {
        ty -= lineHeight(STYLES.cell);
        this.drawLine(l, textX, ty + lineHeight(STYLES.cell) * 0.26, STYLES.cell);
      }
      for (const l of second) {
        ty -= lineHeight(STYLES.cellMono);
        this.drawLine(l, textX, ty + lineHeight(STYLES.cellMono) * 0.26, { ...STYLES.cellMono, color: MUTED });
      }
      this.y = tip;
    });
    if (more > 0) {
      this.y -= 3;
      this.paragraph(`${more} more transfer${more === 1 ? "" : "s"} on this route: see the transfer table.`, STYLES.small);
    }
  }

  private fields(rows: { label: string; value: string; mono?: boolean }[]) {
    const labelW = 112;
    const gap = 8;
    for (const row of rows) {
      const vStyle = row.mono ? STYLES.valueMono : STYLES.value;
      const labels = this.type.wrap(row.label, STYLES.label.face, STYLES.label.size, labelW);
      const values = this.type.wrap(row.value || "–", vStyle.face, vStyle.size, WIDTH - labelW - gap);
      const lh = Math.max(lineHeight(STYLES.label), lineHeight(vStyle));
      // Short rows stay on one page; long ones (a path) continue on the next.
      this.ensure(Math.min(lh * Math.max(labels.length, values.length), lh * 4));
      for (let i = 0; i < Math.max(labels.length, values.length); i += 1) {
        this.ensure(lh);
        this.y -= lh;
        const base = this.y + lh * 0.26;
        const l = labels[i];
        const v = values[i];
        if (l) this.drawLine(l, MARGIN.left, base, STYLES.label);
        if (v) this.drawLine(v, MARGIN.left + labelW + gap, base, vStyle);
      }
      this.y -= 1.5;
    }
  }

  private table(columns: { title: string; width: number; mono?: boolean; right?: boolean }[], rows: string[][]) {
    const pad = 3;
    const total = columns.reduce((a, c) => a + c.width, 0);
    const widths = columns.map((c) => (c.width / total) * WIDTH);
    const xs = widths.map((_, i) => MARGIN.left + widths.slice(0, i).reduce((a, w) => a + w, 0));
    const lh = lineHeight(STYLES.cell);
    const cellLines = (text: string, i: number, style: Style) =>
      this.type.wrap(text, style.face, style.size, widths[i]! - pad * 2);
    const header = columns.map((c, i) => cellLines(c.title, i, STYLES.cellHead));
    const headerH = Math.max(...header.map((l) => l.length)) * lh + pad * 2;
    const drawHeader = () => {
      this.page.drawRectangle({ x: MARGIN.left, y: this.y - headerH, width: WIDTH, height: headerH, color: HEAD_BG });
      header.forEach((lines, i) =>
        lines.forEach((line, k) => this.drawLine(line, xs[i]! + pad, this.y - pad - (k + 1) * lh + lh * 0.26, STYLES.cellHead)),
      );
      this.y -= headerH;
    };
    this.ensure(headerH + lh * 3 + pad * 2);
    drawHeader();
    for (const row of rows) {
      const cells = columns.map((c, i) => {
        const style = c.mono ? STYLES.cellMono : STYLES.cell;
        return { lines: cellLines(row[i] ?? "", i, style), style, right: !!c.right };
      });
      const height = Math.max(1, ...cells.map((c) => c.lines.length));
      // A row that fits on a page is never split; a taller one continues on the next.
      if (this.y - (height * lh + pad * 2) < MARGIN.bottom && height * lh + pad * 2 + headerH < A4[1] - MARGIN.top - MARGIN.bottom) {
        this.newPage();
        drawHeader();
      }
      let done = 0;
      while (done < height) {
        let fit = Math.floor((this.y - MARGIN.bottom - pad * 2) / lh);
        if (fit <= 0) {
          this.newPage();
          drawHeader();
          fit = Math.floor((this.y - MARGIN.bottom - pad * 2) / lh);
        }
        const slice = Math.min(fit, height - done);
        cells.forEach((c, i) => {
          c.lines.slice(done, done + slice).forEach((line, k) => {
            const x = c.right ? xs[i]! + widths[i]! - pad - line.width : xs[i]! + pad;
            this.drawLine(line, x, this.y - pad - (k + 1) * lh + lh * 0.26, c.style);
          });
        });
        const h = slice * lh + pad * 2;
        this.y -= h;
        this.page.drawLine({
          start: { x: MARGIN.left, y: this.y },
          end: { x: MARGIN.left + WIDTH, y: this.y },
          thickness: 0.4,
          color: RULE,
        });
        done += slice;
      }
    }
  }

  private note(title: string, text: string) {
    const bar = 3;
    const pad = 6;
    const inner = WIDTH - bar - pad * 2;
    const lines: { line: Line; style: Style }[] = [
      ...this.type.wrap(title, STYLES.noteTitle.face, STYLES.noteTitle.size, inner).map((line) => ({ line, style: STYLES.noteTitle })),
      ...this.type.wrap(text.trimEnd() || "(empty)", STYLES.note.face, STYLES.note.size, inner).map((line) => ({ line, style: STYLES.note })),
    ];
    this.ensure(Math.min(lines.length, 4) * lineHeight(STYLES.note) + pad * 2);
    this.y -= pad / 2;
    lines.forEach(({ line, style }, k) => {
      const lh = lineHeight(style);
      const first = k === 0;
      const last = k === lines.length - 1;
      const h = lh + (first ? pad / 2 : 0) + (last ? pad / 2 : 0);
      this.ensure(h);
      const top = this.y;
      this.page.drawRectangle({ x: MARGIN.left, y: top - h, width: WIDTH, height: h, color: NOTE_BG });
      this.page.drawRectangle({ x: MARGIN.left, y: top - h, width: bar, height: h, color: NOTE_BAR });
      const base = top - (first ? pad / 2 : 0) - lh + lh * 0.24;
      this.drawLine(line, MARGIN.left + bar + pad, base, style);
      this.y = top - h;
    });
  }

  /** Page numbers and the footer line on every page. */
  footers(text: string) {
    const style = STYLES.footer;
    const lh = lineHeight(style);
    this.pages.forEach((page, i) => {
      const num = `Page ${i + 1} of ${this.pages.length}`;
      const numW = this.type.width(num, style.face, style.size);
      const lines = this.type.wrap(text, style.face, style.size, WIDTH - numW - 16).slice(0, 2);
      page.drawLine({
        start: { x: MARGIN.left, y: MARGIN.bottom - 14 },
        end: { x: MARGIN.left + WIDTH, y: MARGIN.bottom - 14 },
        thickness: 0.4,
        color: RULE,
      });
      const prev = this.page;
      this.page = page;
      lines.forEach((line, k) => this.drawLine(line, MARGIN.left, MARGIN.bottom - 26 - k * lh, style));
      this.drawLine(this.type.wrap(num, style.face, style.size, numW + 1)[0]!, MARGIN.left + WIDTH - numW, MARGIN.bottom - 26, style);
      this.page = prev;
    });
  }
}

async function embedPair(pdf: PDFDocument, files: [Uint8Array, Uint8Array]): Promise<FontPair> {
  // Subset: the font kit then writes proper TrueType (the WOFF files themselves are not
  // valid as embedded fonts), with only the glyphs used.
  const fonts = await Promise.all(files.map((f) => pdf.embedFont(f, { subset: true })));
  return { fonts, sets: fonts.map((f) => new Set(f.getCharacterSet())) };
}

/** The report as PDF bytes. */
export async function renderPdf(doc: ReportDoc, files: FontFiles): Promise<Uint8Array> {
  return (await renderPdfCounted(doc, files)).bytes;
}

/** The report as PDF bytes, with the number of characters its note says were escaped. */
export async function renderPdfCounted(doc: ReportDoc, files: FontFiles): Promise<{ bytes: Uint8Array; escaped: number }> {
  const pdf = await PDFDocument.create();
  pdf.registerFontkit(fontkit);
  const faces = {
    regular: await embedPair(pdf, files.regular),
    bold: await embedPair(pdf, files.bold),
    mono: await embedPair(pdf, files.mono),
  };
  const type = new Typesetter(faces);
  const layout = new Layout(pdf, type);
  for (const b of doc.blocks) layout.block(b);
  const escaped = type.escaped;
  if (escaped > 0)
    layout.block({
      kind: "text",
      style: "small",
      text: `${escaped} character${escaped === 1 ? "" : "s"} in this report could not be shown with its fonts and ${escaped === 1 ? "is" : "are"} written as U+ followed by the character's Unicode code point (for example U+4E2D). The app and the case file keep the text exactly as written.`,
    });
  layout.footers(doc.footer);
  pdf.setTitle(doc.title);
  pdf.setSubject("ChainTrail report: leads are leads, not proof");
  pdf.setCreator("ChainTrail");
  pdf.setProducer(`ChainTrail${doc.appVersion ? ` ${doc.appVersion}` : ""} (pdf-lib)`);
  pdf.setLanguage("en");
  pdf.setCreationDate(doc.generatedAt);
  pdf.setModificationDate(doc.generatedAt);
  return { bytes: await pdf.save(), escaped };
}
