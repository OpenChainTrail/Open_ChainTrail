// Lays out a report (`report.ts`) on A4 pages as a PDF (ADR-0014), with pdf-lib and the
// app's own typefaces (Atkinson Hyperlegible, SIL OFL 1.1) embedded, in the app's colours
// (`reportStyle.ts`, ADR-0058).
//
// The typefaces come split by alphabet (Latin, Latin Extended), so every character is set in
// the first font that has it. A character neither has is never dropped: "→" and a few other
// symbols are written as ASCII ("->"), anything else as its code point ("U+4E2D"), and the
// report says so at its end. This module is loaded only when a PDF is made.

import fontkit from "@pdf-lib/fontkit";
import { LineCapStyle, type PDFFont, type PDFImage, type PDFPage, PDFDocument, rgb } from "pdf-lib";
import type { Block, LeadFact, ReportDoc, RouteStep } from "./report";
import { formatInt, withoutDirection } from "./format";
import { requestEntries } from "./reportEntries";
import { GRAPH_FONT, type GraphPicture, amountGap, amountLines, graphText } from "./reportGraph";
import { type Tag, type TagType, Tagger } from "./pdfTags";
import {
  AMBER_TEXT,
  BAR_COLOURS,
  type BarTone,
  INK as INK_COLOUR,
  MUTED as MUTED_COLOUR,
  PAPER as PAPER_COLOUR,
  RULE as RULE_COLOUR,
  SURFACE as SURFACE_COLOUR,
  SURFACE_2,
  TONES,
  ROUTE as ROUTE_COLOUR,
  ROUTE_WASH,
  TRAIL as TRAIL_COLOUR,
  rgbOf,
} from "./reportStyle";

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

const PORTRAIT: [number, number] = [595.28, 841.89];
const LANDSCAPE: [number, number] = [841.89, 595.28];
const MARGIN = { left: 46, right: 46, top: 54, bottom: 54 };
/** A page break is kept only where the page already holds this share of a page or more
 * (ADR-0089); else the next part follows on the same page, this far below, under a rule. */
const NEAR_EMPTY = 1 / 3;
const BREAK_GAP = 36;
/** Bars up to this height (points) are kept on one page. */
const BARS_TOGETHER = 220;
/** The smallest a report's title is set to stay on one line. */
const COVER_TITLE_LEAST = 19;
/** Words on a tint up to this tall stay on one page. */
const PANEL_TOGETHER = 240;
/** A place of a trace up to this tall stays on one page. */
const PLACE_TOGETHER = 130;
/** The height of a place on one line. */
const COMPACT_PLACE = 14;
/** Characters of a figure under an answer that still read as one. */
const FIGURE_LINE = 170;
/** Characters of an answer past which it is several sentences. */
const ANSWER_LONG = 110;
/** Lines of a paragraph no page break may leave alone. */
const LINES_TOGETHER = 2;
/** The lines a paragraph of `n` lines starts with on one page: all of a short one. */
const linesAtStart = (n: number): number => (n <= LINES_TOGETHER + 1 ? n : LINES_TOGETHER);
/** From this share (in thousandths) on, one outcome fills the strip above the bars. */
const STRIP_WHOLE = 990;

/** A row of the answer's bars on one line: its colour mark, its words, its bar, its share, then its names. */
const BARS = { shareW: 46, swatch: 12, labelW: 226, barW: 84, gap: 8, below: 4 };
/** Where a row's names start, from where its bar does. */
const NAMES_X = BARS.barW + BARS.gap + BARS.shareW;
/** Words under a heading up to this tall (four small lines) lead in to what comes after them. */
const HEADING_WORDS = 56;
/** A graph that would be drawn smaller than this on an upright page gets a page on its side. */
const GRAPH_INLINE = 0.62;

type Colour = ReturnType<typeof rgb>;
const c = (hex: string): Colour => rgb(...rgbOf(hex));
const INK = c(INK_COLOUR);
const MUTED = c(MUTED_COLOUR);
const TRAIL = c(TRAIL_COLOUR);
const ROUTE = c(ROUTE_COLOUR);
const RULE = c(RULE_COLOUR);
const HAIR = rgb(0.9, 0.92, 0.94);
const PAPER = c(PAPER_COLOUR);
const SURFACE = c(SURFACE_COLOUR);
const ZEBRA = rgb(0.965, 0.975, 0.982);
const BAR_TRACK = c(SURFACE_2);
const WHITE = rgb(1, 1, 1);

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
    for (const para of withoutDirection(text).replace(/\r\n?/g, "\n").split("\n")) {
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
        // Longer than a whole line: an id on lines of its own is cut into even parts (its last two characters
        // stood alone on a line), anything else where the line is full.
        if (width === 0 && w <= max * 4) {
          const parts = Math.ceil(w / max + 0.02);
          const each = Math.ceil(token.length / parts);
          const cut = Array.from({ length: Math.ceil(token.length / each) }, (_, k) => token.slice(k * each, (k + 1) * each));
          if (!/[\uD800-\uDFFF]/.test(token) && cut.every((c) => this.width(c, face, size) <= max)) {
            cut.forEach((c, k) => {
              if (k > 0) flush();
              add(c);
            });
            continue;
          }
        }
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
  color: Colour;
}

/** The numbered dot on a route's arrow. */
const STEP_R = 7.5;
/** Said in a route's gap that carries no words of its own. */
const GAP_TEXT = "(the route goes on from another point)";

const STYLES = {
  coverTitle: { face: "bold", size: 25, color: WHITE },
  coverSub: { face: "regular", size: 10.5, color: rgb(0.86, 0.9, 0.93) },
  coverKicker: { face: "bold", size: 8.5, color: rgb(0.94, 0.65, 0.24) },
  metaLabel: { face: "bold", size: 7.4, color: MUTED },
  metaValue: { face: "bold", size: 8.4, color: INK },
  title: { face: "bold", size: 19, color: INK },
  answer: { face: "bold", size: 15.5, color: INK },
  answerFigure: { face: "regular", size: 11, color: MUTED },
  h1: { face: "bold", size: 15, color: INK },
  h2: { face: "bold", size: 12.2, color: TRAIL },
  h3: { face: "bold", size: 10, color: INK },
  normal: { face: "regular", size: 9.4, color: INK },
  bold: { face: "bold", size: 9.4, color: INK },
  small: { face: "regular", size: 8.5, color: MUTED },
  warn: { face: "bold", size: 9.4, color: c(TONES.bad.text) },
  callout: { face: "bold", size: 10.4, color: INK },
  label: { face: "bold", size: 8.5, color: MUTED },
  value: { face: "regular", size: 8.8, color: INK },
  valueMono: { face: "mono", size: 8.5, color: INK },
  cell: { face: "regular", size: 8.5, color: INK },
  cellMuted: { face: "regular", size: 8, color: MUTED },
  cellStrong: { face: "bold", size: 8.5, color: INK },
  cellMono: { face: "mono", size: 7.8, color: INK },
  cellHead: { face: "bold", size: 8, color: WHITE },
  boxName: { face: "bold", size: 8.2, color: INK },
  noteTitle: { face: "bold", size: 8.5, color: c(AMBER_TEXT) },
  note: { face: "regular", size: 9.2, color: INK },
  statLabel: { face: "bold", size: 7.4, color: MUTED },
  statDetail: { face: "regular", size: 8, color: MUTED },
  footer: { face: "regular", size: 7.4, color: MUTED },
  running: { face: "bold", size: 7.4, color: INK },
} satisfies Record<string, Style>;

/** The same look with its small print smaller, for a report that has to keep to its pages: everything it
 * says comes before the size it is said in (`ReportDoc.tight`). */
const TIGHT: Record<keyof typeof STYLES, Style> = {
  ...STYLES,
  metaLabel: { ...STYLES.metaLabel, size: 6.6 },
  small: { ...STYLES.small, size: 8 },
  label: { ...STYLES.label, size: 8.2 },
  valueMono: { ...STYLES.valueMono, size: 8 },
  cell: { ...STYLES.cell, size: 7.9 },
  cellMuted: { ...STYLES.cellMuted, size: 7.4 },
  cellStrong: { ...STYLES.cellStrong, size: 7.9 },
  cellMono: { ...STYLES.cellMono, size: 7.2 },
  cellHead: { ...STYLES.cellHead, size: 7.6 },
  noteTitle: { ...STYLES.noteTitle, size: 7.8 },
  statLabel: { ...STYLES.statLabel, size: 6.8 },
  statDetail: { ...STYLES.statDetail, size: 7.2 },
  footer: { ...STYLES.footer, size: 6.8 },
};

/** Where the first page's picture has its parts, from the left margin. */
const SPLIT = { startX: 44, endX: 176, textX: 200, figureW: 92 };
const STRIP_H = 70;
const FIELDS_TOGETHER = 150;
/** An entry for one payment. */
const PAY = {
  x: 20,
  labelW: 66,
  head: { face: "bold", size: 10.4, color: INK } as Style,
  note: { face: "regular", size: 9.2, color: MUTED } as Style,
};

/** The number on it. */
const STEP_NUMBER: Style = { ...STYLES.cellStrong, size: 8, color: PAPER };

const lineHeight = (s: Style) => s.size * 1.36;

/** What a page number is until the first pass has counted the pages: as wide as a real one. */
const NO_PAGE = "00";

const graphScaleOf = (p: GraphPicture): number => Math.min(0.9, (PORTRAIT[0] - MARGIN.left - MARGIN.right - 20) / p.width, 470 / p.height);

/** A graph without room on a page filled less than this waits for the next one. */
const OPENS_NEXT = 0.8;

/** Whether a graph can be read on an upright page, in the text. */
export const graphInline = (p: GraphPicture): boolean => graphScaleOf(p) >= GRAPH_INLINE;

/** Places blocks on pages, top to bottom. */
class Layout {
  pages: PDFPage[] = [];
  /** The page each heading starts on (from 1), in the order of the headings. */
  headingPages: number[] = [];
  /** The first page opens with the cover: no running head there. */
  covered = false;
  /** A figure on a page of its own is being drawn: nothing moves to another page. */
  private held = false;
  private waiting: (() => void)[] = [];
  /** An upright figure with no room left on its page: it opens the next one, and the text goes on
   * before it, so that no page is left half empty. */
  private opening: (() => void)[] = [];
  /** A table is being drawn. */
  private inTable = false;
  /** Headings counted so far (a graph's title is one). */
  private ordinal = 0;
  /** What each drawn line belongs to, for a screen reader. */
  readonly tags = new Tagger();
  private page!: PDFPage;
  private y = 0;
  private pw = PORTRAIT[0];
  private ph = PORTRAIT[1];

  constructor(
    private pdf: PDFDocument,
    private type: Typesetter,
    /** Heading pages from an earlier pass (the contents list prints them); null on the first. */
    private known: number[] | null,
    private images: Map<Uint8Array, PDFImage>,
    private look: Record<keyof typeof STYLES, Style> = STYLES,
  ) {
    this.newPage();
  }

  /** Draws the figures that wait for a page of their own, each on one. */
  flush() {
    const waiting = this.waiting;
    this.waiting = [];
    for (const draw of waiting) draw();
    const opening = this.opening;
    this.opening = [];
    for (const draw of opening) draw();
  }

  private get width(): number {
    return this.pw - MARGIN.left - MARGIN.right;
  }

  private newPage(size: [number, number] = PORTRAIT) {
    // Figures waiting for a page of their own come where the text turns the page, but never
    // between two rows of a table.
    const turns = size === PORTRAIT && !this.held && !this.inTable;
    const opening = turns ? this.opening : [];
    if (turns) {
      this.opening = [];
      this.flush();
    }
    this.page = this.pdf.addPage(size);
    this.tags.watch(this.page);
    this.pages.push(this.page);
    [this.pw, this.ph] = size;
    this.y = this.ph - MARGIN.top;
    for (const draw of opening) draw();
  }

  /** How much of this page's text area is used, from 0 to 1. */
  private filled(): number {
    return (this.ph - MARGIN.top - this.y) / (this.ph - MARGIN.top - MARGIN.bottom);
  }

  private atTop(): boolean {
    return this.y >= this.ph - MARGIN.top - 0.01;
  }

  /** Room for `h` more points on this page, else a new page. */
  private ensure(h: number) {
    if (this.held) return;
    if ((this.y - h < MARGIN.bottom && !this.atTop()) || this.pw !== PORTRAIT[0]) this.newPage();
    // The new page opened with a figure and has no room left either.
    if (this.y - h < MARGIN.bottom && !this.atTop()) this.newPage();
  }

  private space(h: number) {
    if (!this.atTop()) this.y -= h;
  }

  private drawLine(line: Line, x: number, y: number, style: Style) {
    // Neighbouring runs of one font are written as one piece, spaces included: a screen reader
    // and a search then find the words apart (the widths add up, so nothing moves).
    const draw = () => {
      let cx = x;
      let piece: { text: string; font: PDFFont; x: number } | null = null;
      const put = () => {
        if (piece?.text.trim()) this.page.drawText(piece.text, { x: piece.x, y, size: style.size, font: piece.font, color: style.color });
        piece = null;
      };
      for (const r of line.runs) {
        this.type.escaped += r.escaped;
        if (piece && piece.font !== r.font) put();
        piece ??= { text: "", font: r.font, x: cx };
        piece.text += r.text;
        cx += r.width;
      }
      put();
    };
    if (line.runs.some((r) => r.text.trim())) this.tags.text(this.page, draw);
    else draw();
  }

  private rect(x: number, y: number, w: number, h: number, color: Colour, border?: Colour) {
    this.page.drawRectangle({ x, y, width: w, height: h, color, ...(border ? { borderColor: border, borderWidth: 0.6 } : {}) });
  }

  private rule(y: number, color: Colour = RULE, thickness = 0.5, x = MARGIN.left, w = this.width) {
    this.page.drawLine({ start: { x, y }, end: { x: x + w, y }, thickness, color });
  }

  /** Wrapped text at `x`, `width` wide, line by line across pages. */
  private paragraph(text: string, style: Style, x = MARGIN.left, width = this.width, tag: TagType = "P") {
    const lh = lineHeight(style);
    this.tags.leafUnlessTaken(tag, () => {
      const lines = this.type.wrap(text, style.face, style.size, width);
      lines.forEach((line, k) => {
        // Never one line of a paragraph alone at the foot of a page or at the top of the next.
        const left = lines.length - k;
        this.ensure(lh * (k === 0 ? linesAtStart(lines.length) : left <= LINES_TOGETHER ? left : 1));
        this.y -= lh;
        this.drawLine(line, x, this.y + lh * 0.26, style);
      });
    });
  }

  /** The room the start of `blocks[at]` takes: what a heading above it has to stay with. A part
   * whose first words are short takes what comes after them too, so that a table never starts a
   * page without its heading. */
  private startHeight(blocks: readonly Block[], at: number): number {
    const b = blocks[at];
    if (!b) return 0;
    switch (b.kind) {
      case "heading":
        return lineHeight(b.level === 1 ? this.look.h1 : b.level === 2 ? this.look.h2 : this.look.h3) * 2 + 8 + this.startHeight(blocks, at + 1);
      case "text": {
        const style = this.look[b.style ?? "normal"];
        const h = this.textHeight(b.text, style);
        if (b.style === "warn") return Math.min(h, PANEL_TOGETHER) + 16;
        const next = blocks[at + 1]?.kind;
        const more = blocks[at + 1];
        const with_ = next === "table" || next === "bars" || next === "fields" || next === "list" || next === "place" || next === "pay" || next === "lines" || (more?.kind === "text" && more.style === "small");
        return h <= HEADING_WORDS || next === "place" ? h + 5 + (with_ ? this.startHeight(blocks, at + 1) : 0) : lineHeight(style) * LINES_TOGETHER;
      }
      case "table":
        return b.entries && b.rows.length > 0 ? this.placeLaid(requestEntries(b.rows)[0]!).start : this.tableStart(b.columns, b.rows);
      case "callout":
      case "note":
        // An answer whose bars may go over the page: its sentence, and the largest of them here.
        if (b.kind === "callout" && b.flow && blocks[at + 1]?.kind === "bars") return this.textHeight(b.text, this.look.callout, this.width - 20) + 23 + this.startHeight(blocks, at + 1);
        if (b.kind === "callout" && b.flow) return Math.min(this.textHeight(b.text, this.look.callout, this.width - 20), lineHeight(this.look.callout) * 4) + 16;
        return Math.min(this.textHeight(b.text, this.look.callout, this.width - 20), PANEL_TOGETHER) + 16 + (blocks[at + 1]?.kind === "bars" ? 7 + this.startHeight(blocks, at + 1) : 0);
      case "bars": {
        const { strip, rows } = this.barsHeights(b.rows);
        const all = strip + rows.reduce((a, h) => a + h, 0);
        return !b.flow && all <= BARS_TOGETHER ? all + this.underBars(blocks, at + 1) : strip + (rows[0] ?? 0);
      }
      case "place":
        return this.placeLaid(b).start;
      case "pay":
        return this.payHeight(b);
      case "fields": {
        // A short list is read as one: on one page with its heading.
        const h = b.rows.reduce((n, r) => n + 14 + 11 * (r.value.split("\n").length - 1), 0);
        return h <= FIELDS_TOGETHER ? h : 44;
      }
      case "strip":
        return STRIP_H + 35;
      default:
        return 44;
    }
  }

  /** `blocks`, `at`: the report's blocks and this one's place in them, so that a heading stays
   * with what it heads and a route with its heading and its key. */
  block(b: Block, blocks: readonly Block[] = [], at = 0) {
    const next = blocks[at + 1];
    const then = blocks[at + 2];
    // After a figure on a page of its own, the text goes on upright.
    if (this.pw !== PORTRAIT[0] && !this.held) this.newPage();
    switch (b.kind) {
      case "cover":
        this.tags.block("Div", () => (b.slim ? this.slimCover(b.title, b.subtitle, b.meta) : this.cover(b.title, b.subtitle, b.meta)));
        return;
      case "lead":
        this.tags.block("Div", () => this.lead(b));
        return;
      case "split":
        this.split(b);
        return;
      case "next":
        this.tags.leaf("P", () => this.next(b.bold, b.text));
        return;
      case "strip":
        this.strip(b);
        return;
      case "pay":
        this.tags.block("Div", () => this.pay(b, blocks[at - 1]?.kind === "heading"));
        return;
      case "lines":
        this.tags.block("Table", () => this.lines(b));
        return;
      case "ask":
        this.tags.block("Div", () => this.ask(b));
        return;
      case "title":
        this.paragraph(b.text, this.look.title, MARGIN.left, this.width, "H1");
        this.y -= 3;
        this.rule(this.y, TRAIL, 2.2, MARGIN.left, 44);
        this.y -= 10;
        return;
      case "heading": {
        const style = b.level === 1 ? this.look.h1 : b.level === 2 ? this.look.h2 : this.look.h3;
        this.space(b.level === 1 ? 16 : b.level === 2 ? 12 : 8);
        // Keep a heading with the start of what follows it, and with a whole route that fits on a page.
        // A heading, a few words and then a table: the heading goes where the table starts, never
        // alone with its words at the foot of the page before (`startHeight`).
        // Over an answer and its bars, measured as drawn: they took a new page with room left for them.
        const answer = b.level === 2 && next?.kind === "callout" && then?.kind === "bars";
        this.ensure(Math.min((answer ? this.textHeight(b.text, style) + 8 : lineHeight(style) * 2) + this.startHeight(blocks, at + 1), (this.ph - MARGIN.top - MARGIN.bottom) / 2));
        if (next?.kind === "route") this.together(lineHeight(style) * 2 + 10 + this.routeHeight(next.title, next.steps, next.notes) + this.keyHeight(then));
        this.headingPages[this.ordinal++] = this.pages.length;
        // The cover's or the title's line is the first heading; a part's comes under it.
        this.paragraph(b.text, style, MARGIN.left, this.width, b.level === 1 ? "H2" : b.level === 2 ? "H3" : "H4");
        if (b.level === 1) {
          // A rule under the whole line, its start in the report's colour.
          this.rule(this.y - 3, RULE, 0.8);
          this.rule(this.y - 3, TRAIL, 2.2, MARGIN.left, 44);
          this.y -= 10;
        } else if (b.level === 2) {
          this.rule(this.y - 2.5, RULE, 0.6);
          this.y -= 8;
        } else this.y -= 2;
        return;
      }
      case "text":
        if (b.style === "warn") {
          this.tags.leaf("P", () => this.panel("", b.text, TONES.bad, this.look.warn));
          this.y -= 6;
          return;
        }
        this.paragraph(b.text, this.look[b.style ?? "normal"]);
        this.y -= 5;
        return;
      case "callout":
        // An answer and its bars are read as one: never the sentence here and its bars over the leaf.
        if (next?.kind === "bars") this.together(this.startHeight(blocks, at));
        this.tags.leaf("P", () => this.panel("", b.text, TONES[b.tone], this.look.callout, b.flow === true));
        this.y -= 8;
        return;
      case "stats":
        // Clear of a list of details right above it (the payment's).
        this.space(6);
        this.tags.block("Div", () => this.stats(b.items));
        this.y -= 10;
        return;
      case "fields":
        this.tags.block("Div", () => this.fields(b.rows));
        this.y -= 5;
        return;
      case "list":
        this.tags.block("L", () => {
          for (const item of b.items) {
            const style = b.mono ? this.look.valueMono : this.look.normal;
            const lh = lineHeight(style);
            // The room its text starts with, so that a bullet is never left without it.
            this.ensure(lh * linesAtStart(this.type.wrap(item, style.face, style.size, this.width - 12).length));
            this.page.drawCircle({ x: MARGIN.left + 4, y: this.y - lh * 0.55, size: 1.5, color: TRAIL });
            this.tags.block("LI", () => this.paragraph(item, style, MARGIN.left + 12, this.width - 12, "LBody"));
            this.y -= 1.5;
          }
        });
        this.y -= 4;
        return;
      case "table":
        if (b.entries) {
          for (const e of requestEntries(b.rows)) this.place(e);
          return;
        }
        this.inTable = true;
        this.tags.block("Table", () => this.table(b.columns, b.rows, Math.min(this.keyHeight(next), HEADING_WORDS)));
        this.inTable = false;
        this.y -= 8;
        return;
      case "place":
        this.place(b);
        return;
      case "answer":
        this.tags.block("Div", () => this.answer(b));
        return;
      case "points":
        this.tags.block("L", () => {
          for (const x of b.items) this.point(x.line, x.text);
        });
        this.y -= 3;
        return;
      case "note":
        this.tags.leaf("P", () => this.panel(b.title, b.text, TONES.caution, this.look.note));
        this.y -= 7;
        return;
      case "bars":
        this.tags.block("Div", () => this.bars(b.rows, b.flow === true, this.underBars(blocks, at + 1)));
        this.y -= BARS.below;
        return;
      case "route":
        // A route is kept on one page, with the key under it when that follows.
        this.together(this.routeHeight(b.title, b.steps, b.notes) + this.keyHeight(next));
        this.tags.block("Div", () => this.route(b.title, b.steps, b.notes));
        this.y -= 6;
        return;
      case "graph": {
        const ordinal = this.ordinal++;
        // Too wide to read on an upright page: it waits for a page on its side, which comes
        // where the text next turns the page, so no page is left half empty for it.
        if (this.graphScale(b.picture) < GRAPH_INLINE) this.waiting.push(() => this.graph(b.title, b.picture, b.caption, ordinal, true));
        else if (this.filled() < OPENS_NEXT && !this.fitsUpright(b.picture, b.caption)) this.opening.push(() => this.graph(b.title, b.picture, b.caption, ordinal, false, b.small));
        else this.graph(b.title, b.picture, b.caption, ordinal, false, b.small);
        return;
      }
      case "image":
        this.image(b.title, b.png, b.width, b.height, b.caption);
        return;
      case "contents":
        this.contents(b.items);
        return;
      case "pagebreak":
        if (this.atTop()) return;
        // A break never leaves a page less than a third full (ADR-0089: a case report gave a page
        // to its notes alone): the next part goes on below, under a rule. Not while a figure
        // waits for its page: it comes where its part ends.
        if (this.opening.length) this.flush();
        if (this.pw === PORTRAIT[0] && !this.held && this.waiting.length === 0 && this.filled() < NEAR_EMPTY) {
          this.y -= BREAK_GAP;
          this.rule(this.y + BREAK_GAP / 2, RULE, 0.8);
          return;
        }
        this.newPage();
        return;
    }
  }

  /** `text` wrapped with the words of `bold` in it set bold. */
  private mixed(text: string, bold: string | null, size: number, max: number): Line[] {
    const clean = withoutDirection(text);
    const from = bold ? clean.indexOf(withoutDirection(bold)) : -1;
    const to = from + (bold ? withoutDirection(bold).length : 0);
    const lines: Line[] = [];
    let line: Line = { runs: [], width: 0 };
    let at = 0;
    for (const word of clean.split(/(?<= )/)) {
      const [start, end] = [at, at + word.length];
      at = end;
      // A word half in the bold part (its full stop outside) is two pieces.
      const cuts = [start, ...(from >= 0 ? [from, to] : []).filter((x) => x > start && x < end), end];
      const runs = cuts.slice(1).flatMap((x, k) => this.type.runs(clean.slice(cuts[k]!, x), from >= 0 && cuts[k]! >= from && cuts[k]! < to ? "bold" : "regular", size));
      const width = runs.reduce((a, r) => a + r.width, 0);
      if (line.runs.length > 0 && line.width + width - (word.endsWith(" ") ? this.type.width(" ", "regular", size) : 0) > max) {
        lines.push(line);
        line = { runs: [], width: 0 };
      }
      if (line.runs.length === 0 && width > max) {
        const cut = this.type.wrap(word, "regular", size, max);
        lines.push(...cut.slice(0, -1));
        line = cut[cut.length - 1]!;
        continue;
      }
      line = { runs: [...line.runs, ...runs], width: line.width + width };
    }
    return [...lines, line];
  }

  /** The app's mark: a trail of three points. */
  private mark(x: number, y: number, k: number) {
    const blue = c("#6ea8cf");
    this.page.drawLine({ start: { x, y }, end: { x: x + 21 * k, y: y - 12 * k }, thickness: 2 * k, color: c("#7fa9c4") });
    this.page.drawLine({ start: { x: x + 21 * k, y: y - 12 * k }, end: { x: x + 42 * k, y: y - 5 * k }, thickness: 2 * k, color: c("#7fa9c4") });
    this.page.drawCircle({ x, y, size: 4.5 * k, color: blue });
    this.page.drawCircle({ x: x + 21 * k, y: y - 12 * k, size: 4.5 * k, color: blue });
    this.page.drawCircle({ x: x + 42 * k, y: y - 5 * k, size: 6 * k, color: c("#f0a03c") });
  }

  /** A filled shape with round corners; `y` is its top. */
  private round(x: number, y: number, w: number, h: number, r: number, color: Colour) {
    this.page.drawSvgPath(`M ${r} 0 L ${w - r} 0 Q ${w} 0 ${w} ${r} L ${w} ${h - r} Q ${w} ${h} ${w - r} ${h} L ${r} ${h} Q 0 ${h} 0 ${h - r} L 0 ${r} Q 0 0 ${r} 0 Z`, { x, y, color, borderWidth: 0 });
  }

  /** The few facts a report opens with, side by side between two rules. */
  private facts(facts: readonly LeadFact[]) {
    const gap = 18;
    const w = (this.width - gap * (facts.length - 1)) / facts.length;
    const label: Style = { face: "regular", size: 9.6, color: MUTED };
    const laid = facts.map((f) => {
      let size = 14.5;
      while (size > 11 && this.type.wrap(f.value, "bold", size, w).length > 2) size -= 0.5;
      return { f, size, values: this.type.wrap(f.value, "bold", size, w), more: this.type.wrap(f.more, "regular", 10, w) };
    });
    const more: Style = { face: "regular", size: 10, color: MUTED };
    const h = Math.max(...laid.map((l) => lineHeight(label) + 2 + l.values.length * l.size * 1.26 + l.more.length * lineHeight(more)));
    this.y -= 8;
    this.rule(this.y, c(SURFACE_2), 0.8);
    const top = this.y - 9;
    laid.forEach((l, i) => {
      const x = MARGIN.left + i * (w + gap);
      let y = top - lineHeight(label);
      this.tags.leaf("P", () => {
        this.drawLine(this.type.wrap(l.f.label, "regular", label.size, w)[0]!, x, y + lineHeight(label) * 0.27, label);
        y -= 2;
        for (const line of l.values) {
          y -= l.size * 1.26;
          this.drawLine(line, x, y + l.size * 0.28, { face: "bold", size: l.size, color: l.f.bad ? c(TONES.bad.bar) : INK });
        }
        for (const line of l.more) {
          y -= lineHeight(more);
          this.drawLine(line, x, y + lineHeight(more) * 0.27, more);
        }
      });
    });
    this.y = top - h - 9;
    this.rule(this.y, c(SURFACE_2), 0.8);
    this.y -= 4;
  }

  /** A report's opening: what it is, and its few facts. */
  private lead(b: Extract<Block, { kind: "lead" }>) {
    this.covered = true;
    const top = this.ph - 36;
    this.mark(MARGIN.left + 4, top, 0.75);
    const brand: Style = { face: "bold", size: 11, color: INK };
    this.tags.leaf("P", () => {
      this.drawLine(this.type.wrap("OpenChainTrail", "bold", brand.size, this.width)[0]!, MARGIN.left + 50, top - 8, brand);
      const made = this.type.wrap(b.made, "regular", brand.size, this.width)[0]!;
      this.drawLine(made, MARGIN.left + this.width - made.width, top - 8, { ...brand, face: "regular", color: MUTED });
    });
    this.y = top - 30;
    this.tags.leaf("H1", () => this.paragraph(b.report, { face: "bold", size: 21, color: INK }));
    this.facts(b.facts);
    for (const n of b.notes) {
      this.y -= 5;
      this.paragraph(n, this.look.normal);
    }
    this.y -= 12;
  }

  /** A word on a round tint; returns its width. */
  private chip(word: string, x: number, base: number): number {
    const st: Style = { face: "bold", size: 8.8, color: c(word === "Possibly" ? AMBER_TEXT : TONES.info.text) };
    const line = this.type.wrap(word, st.face, st.size, 200)[0]!;
    this.round(x, base + 9.6, line.width + 13, 13.4, 6.7, c(word === "Possibly" ? TONES.caution.wash : TONES.info.wash));
    this.drawLine(line, x + 6.5, base, st);
    return line.width + 13;
  }

  /** A point of a picture: the payment's diamond, or a round one with what it is drawn in it. */
  private dot(x: number, y: number, r: number, tone: BarTone, glyph: string | null) {
    this.page.drawCircle({ x, y, size: r, color: c(BAR_COLOURS[tone]) });
    if (glyph) this.page.drawSvgPath(glyph, { x, y, scale: r / 14, borderColor: WHITE, borderWidth: 2, borderLineCap: LineCapStyle.Round });
  }

  private diamond(x: number, y: number, r: number) {
    this.page.drawSvgPath(`M 0 ${-r} L ${r} 0 L 0 ${r} L ${-r} 0 Z`, { x, y, color: INK, borderColor: ROUTE, borderWidth: 2.2 });
  }

  /** How a row of the picture is set: its words in lines, and its height. */
  private splitLaid(r: Extract<Block, { kind: "split" }>["rows"][number], least: number) {
    const width = this.width - SPLIT.textX - SPLIT.figureW;
    const chipW = r.chip ? this.type.width(r.chip, "bold", 8.8) + 20 : 0;
    let size = 13.5;
    while (size > 10.5 && this.type.width(r.name, "bold", size) > width - chipW) size -= 0.5;
    const name: Style = { face: "bold", size, color: INK };
    const more: Style = { face: "regular", size: 10, color: MUTED };
    const names = this.type.wrap(r.name, "bold", size, width - chipW);
    const words = [r.what, r.when].filter(Boolean).flatMap((x) => this.type.wrap(x, "regular", more.size, width));
    const h = names.length * size * 1.28 + words.length * lineHeight(more);
    return { name, more, names, words, h, row: Math.max(least, h + 12) };
  }

  /** The payment and where its money went, as one picture. */
  private split(b: Extract<Block, { kind: "split" }>) {
    const least = b.rows.length > 4 ? 43 : b.rows.length > 3 ? 54 : 62;
    const laid = b.rows.map((r) => this.splitLaid(r, least));
    const h = Math.max(laid.reduce((a, l) => a + l.row, 0), 96);
    this.ensure(h);
    const top = this.y;
    const mid = h / 2;
    const px = (x: number) => MARGIN.left + x;
    const told = `${b.amount} ${b.word}. ${b.rows.map((r) => [`${r.share}, ${r.amount}: ${r.name}${r.chip ? ` (${r.chip.toLowerCase()})` : ""}`, r.what, r.when].filter(Boolean).join(", ")).join(". ")}`;
    this.tags.figure(this.page, told, [MARGIN.left, top - h, MARGIN.left + this.width, top], () => {
      const { startX, endX } = SPLIT;
      const middles = laid.map((l, i) => laid.slice(0, i).reduce((a, x) => a + x.row, 0) + l.row / 2);
      b.rows.forEach((r, i) => {
        const y = middles[i]!;
        const w = Math.max(1.1, (r.permille / 1000) * 10);
        const path = b.back
          ? `M ${endX - 14} ${y} C ${endX - 82} ${y} ${startX + 96} ${mid} ${startX + 24} ${mid}`
          : `M ${startX + 15} ${mid} C ${startX + 82} ${mid} ${endX - 96} ${y} ${endX - 20} ${y}`;
        const color = c(BAR_COLOURS[r.tone]);
        this.page.drawSvgPath(path, { x: MARGIN.left, y: top, borderColor: color, borderWidth: w, borderOpacity: 0.55 });
        if (!b.back) this.page.drawSvgPath(`M ${endX - 23} ${y - 5 - w / 3} L ${endX - 14} ${y} L ${endX - 23} ${y + 5 + w / 3} Z`, { x: MARGIN.left, y: top, color, borderWidth: 0 });
      });
      if (b.back) this.page.drawSvgPath(`M ${startX + 29} ${mid - 8} L ${startX + 16} ${mid} L ${startX + 29} ${mid + 8} Z`, { x: MARGIN.left, y: top, color: c("#4d6b7f"), borderWidth: 0 });
      this.diamond(px(startX), top - mid, 16);
      const amount: Style = { face: "bold", size: 10.5, color: INK };
      while (amount.size > 7.5 && this.type.width(b.amount, "bold", amount.size) > 96) amount.size -= 0.5;
      this.centred(b.amount, Math.max(px(startX), MARGIN.left + this.type.width(b.amount, "bold", amount.size) / 2), top - mid - 31, amount, true);
      this.centred(b.word, px(startX), top - mid - 43, { face: "regular", size: 9, color: MUTED }, true);
      b.rows.forEach((r, i) => {
        const l = laid[i]!;
        const y = top - middles[i]!;
        this.dot(px(endX), y, 13, r.tone, r.glyph);
        let ty = y + l.h / 2;
        l.names.forEach((line, k) => {
          ty -= l.name.size * 1.28;
          this.drawLine(line, px(SPLIT.textX), ty + l.name.size * 0.3, l.name);
          if (r.chip && k === l.names.length - 1) this.chip(r.chip, px(SPLIT.textX) + line.width + 7, ty + l.name.size * 0.3);
        });
        for (const line of l.words) {
          ty -= lineHeight(l.more);
          this.drawLine(line, px(SPLIT.textX), ty + lineHeight(l.more) * 0.27, l.more);
        }
        const share: Style = { face: "bold", size: r.share.length > 5 ? 12 : 16.5, color: INK };
        const s = this.type.wrap(r.share, "bold", share.size, 200)[0]!;
        const a = this.type.wrap(r.amount, "bold", 9.6, 200)[0]!;
        this.drawLine(s, px(this.width) - s.width, y + 1, share);
        this.drawLine(a, px(this.width) - a.width, y - 13, { face: "bold", size: 9.6, color: MUTED });
        if (i < laid.length - 1) this.rule(y - l.row / 2, c(SURFACE_2), 0.8, px(SPLIT.textX), this.width - SPLIT.textX);
      });
    });
    this.y = top - h - 14;
  }

  /** What to do now, set apart. */
  private next(bold: string, text: string) {
    const st: Style = { face: "regular", size: 12.5, color: INK };
    const lines = this.mixed(`${bold} ${text}`.trim(), bold, st.size, this.width - 30);
    const lh = lineHeight(st);
    const h = lines.length * lh + 20;
    this.ensure(h);
    this.round(MARGIN.left, this.y, this.width, h, 9, c(ROUTE_WASH));
    lines.forEach((l, k) => this.drawLine(l, MARGIN.left + 15, this.y - 10 - (k + 1) * lh + lh * 0.28, st));
    this.y -= h + 9;
  }

  /** The biggest route in one line across the page. */
  private strip(b: Extract<Block, { kind: "strip" }>) {
    const n = b.points.length;
    const edge = 46;
    const dx = (this.width - edge * 2) / Math.max(1, n - 1);
    const name: Style = { face: "bold", size: 9.6, color: INK };
    const note: Style = { face: "regular", size: 8.6, color: MUTED };
    const words = b.points.map((p, i) => {
      const room = i === 0 || i === n - 1 ? edge * 2 - 2 : dx - 6;
      return { names: this.type.wrap(p.name, "bold", name.size, room).slice(0, 3), notes: p.note ? this.type.wrap(p.note, "regular", note.size, room).slice(0, 2) : [] };
    });
    const h = STRIP_H + 11.5 * Math.max(...words.map((w) => w.names.length + w.notes.length));
    this.ensure(h);
    const top = this.y;
    const X = (i: number) => MARGIN.left + edge + dx * i;
    const y = top - 36;
    const told = b.points.map((p, i) => `${[p.name, p.note].filter(Boolean).join(", ")}${b.links[i] ? `: ${[b.links[i]!.over, b.links[i]!.under].filter(Boolean).join(", ")}, to ` : ""}`).join("");
    this.tags.figure(this.page, told, [MARGIN.left, top - h, MARGIN.left + this.width, top], () => {
      b.links.forEach((l, i) => {
        const [from, to] = [X(i) + 18, X(i + 1) - 16];
        this.page.drawLine({ start: { x: from, y }, end: { x: to - 9, y }, thickness: l.gap ? 1.4 : 3, color: ROUTE, ...(l.gap ? { dashArray: [3, 3] } : {}) });
        this.page.drawSvgPath("M -10 -6 L 0 0 L -10 6 Z", { x: to, y, color: ROUTE, borderWidth: 0 });
        const over: Style = { face: "bold", size: 9.6, color: INK };
        while (over.size > 7 && this.type.width(l.over, "bold", over.size) > dx - 8) over.size -= 0.4;
        const under: Style = { face: "regular", size: 8.6, color: MUTED };
        if (l.over) this.centred(l.over, (X(i) + X(i + 1)) / 2, y + 14, over);
        this.type.wrap(l.under, "regular", under.size, dx - 36).slice(0, 2).forEach((line, k) => this.drawLine(line, (X(i) + X(i + 1) - line.width) / 2, y - 16 - k * 10, under));
      });
      b.points.forEach((p, i) => {
        if (p.kind === "start") this.diamond(X(i), y, 13);
        else if (p.kind === "end") this.dot(X(i), y, 13, b.tone, b.glyph);
        else this.page.drawCircle({ x: X(i), y, size: 11, color: c("#71899b") });
        const { names, notes } = words[i]!;
        names.forEach((line, k) => this.drawLine(line, X(i) - line.width / 2, y - 34 - k * 11.5, name));
        notes.forEach((line, k) => this.drawLine(line, X(i) - line.width / 2, y - 34 - (names.length + k) * 11.5, note));
      });
    });
    this.y = top - h;
  }

  private payHeight(b: Extract<Block, { kind: "pay" }>): number {
    const width = this.width - PAY.x - PAY.labelW;
    return lineHeight(PAY.head) + 1 + b.rows.reduce((a, r) => a + this.textHeight(r.value, this.look.cellMono, width) + 1.2, 0) + (b.note ? this.textHeight(b.note, PAY.note, this.width - PAY.x) + 1 : 0) + 15;
  }

  /** One payment: when and how much, then the ids it is found by. */
  private pay(b: Extract<Block, { kind: "pay" }>, first: boolean) {
    this.ensure(this.payHeight(b));
    // Under a heading its own rule stands already.
    if (!first) this.rule(this.y, c(SURFACE_2), 0.8);
    this.y -= first ? 2 : 7;
    const x = MARGIN.left + PAY.x;
    const lh = lineHeight(PAY.head);
    this.y -= lh;
    const base = this.y + lh * 0.27;
    this.tags.leaf("P", () => {
      this.drawLine(this.type.wrap(b.n, "bold", PAY.head.size, 60)[0]!, MARGIN.left, base, { ...PAY.head, color: TRAIL });
      this.drawLine(this.type.wrap(b.title, "bold", PAY.head.size, this.width)[0]!, x, base, PAY.head);
      const figure = this.type.wrap(b.figure, "bold", PAY.head.size, this.width)[0]!;
      this.drawLine(figure, MARGIN.left + this.width - figure.width, base, PAY.head);
    });
    this.y -= 1;
    for (const r of b.rows) {
      const mono = this.look.cellMono;
      const lines = this.type.wrap(r.value, mono.face, mono.size, this.width - PAY.x - PAY.labelW);
      this.tags.leaf("P", () =>
        lines.forEach((l, k) => {
          this.y -= lineHeight(mono);
          const at = this.y + lineHeight(mono) * 0.27;
          if (k === 0) this.drawLine(this.type.wrap(r.label, "regular", PAY.note.size, PAY.labelW)[0]!, x, at, PAY.note);
          this.drawLine(l, x + PAY.labelW, at, mono);
        }),
      );
      this.y -= 1.2;
    }
    if (b.note) this.paragraph(b.note, PAY.note, x, this.width - PAY.x);
    this.y -= 8;
  }

  /** Many of one kind, a line each, in columns. */
  private lines(b: Extract<Block, { kind: "lines" }>) {
    const gap = 8;
    const head: Style = { face: "regular", size: 8.4, color: MUTED };
    const styles = b.columns.map((k): Style => (k.mono ? { ...this.look.cellMono, size: 7.5 } : k.right ? { ...this.look.cellStrong, size: 8.6 } : { ...this.look.cell, size: 8.6 }));
    const widths = b.columns.map((k) => k.width * this.width);
    const row = (cells: string[], look: Style[], tag: "TH" | "TD") => {
      const laid = cells.map((x, i) => this.type.wrap(x, look[i]!.face, look[i]!.size, widths[i]! - (i < widths.length - 1 ? gap : 0)));
      const lh = 11.4;
      const h = Math.max(...laid.map((l) => l.length)) * lh + 3.6;
      this.ensure(h);
      this.tags.block("TR", () => {
        let x = MARGIN.left;
        laid.forEach((ls, i) => {
          this.tags.leaf(tag, () => ls.forEach((l, k) => this.drawLine(l, b.columns[i]!.right ? x + widths[i]! - l.width : x, this.y - (k + 1) * lh + 1.2, look[i]!)));
          x += widths[i]!;
        });
      });
      this.y -= h;
      this.rule(this.y, c(SURFACE_2), 0.6);
    };
    row(b.columns.map((k) => k.title), b.columns.map(() => head), "TH");
    for (const r of b.rows) row(r, styles, "TD");
    this.y -= 8;
  }

  /** What a company is asked, over its payments. */
  private ask(b: Extract<Block, { kind: "ask" }>) {
    const pad = 12;
    const q: Style = { face: "bold", size: 13, color: INK };
    const st: Style = { face: "regular", size: 10, color: MUTED };
    const inner = this.width - pad * 2;
    const [qs, ts] = [this.type.wrap(b.question, q.face, q.size, inner), this.type.wrap(b.text, st.face, st.size, inner)];
    const item: Style = { face: "regular", size: 11, color: INK };
    const asks = b.asks.map((a) => this.type.wrap(a, item.face, item.size, inner - 16));
    const listed = asks.reduce((n, l) => n + l.length * lineHeight(item), 0) + (asks.length > 0 ? 10 : 0);
    const mono = this.look.cellMono;
    const rows = b.rows.map((r) => {
      const style = r.mono ? mono : this.look.value;
      return { label: r.label, style, lines: this.type.wrap(r.value, style.face, style.size, inner - PAY.labelW) };
    });
    const told = rows.reduce((n, r) => n + r.lines.length * lineHeight(r.style) + 1.2, rows.length > 0 ? 5 : 0);
    const h = pad * 1.6 + qs.length * lineHeight(q) + ts.length * lineHeight(st) + told + listed;
    this.ensure(h);
    this.round(MARGIN.left, this.y, this.width, h, 9, SURFACE);
    let y = this.y - pad * 0.8;
    const put = (lines: Line[], s: Style, x = MARGIN.left + pad) => {
      for (const l of lines) {
        y -= lineHeight(s);
        this.drawLine(l, x, y + lineHeight(s) * 0.27, s);
      }
    };
    this.tags.leaf("P", () => put(qs, q));
    this.tags.leaf("P", () => put(ts, st));
    if (rows.length > 0) y -= 5;
    for (const r of rows) {
      this.tags.leaf("P", () => {
        this.drawLine(this.type.wrap(r.label, "regular", PAY.note.size, PAY.labelW)[0]!, MARGIN.left + pad, y - lineHeight(r.style) * 0.73, PAY.note);
        put(r.lines, r.style, MARGIN.left + pad + PAY.labelW);
      });
      y -= 1.2;
    }
    if (asks.length > 0) y -= 5;
    asks.forEach((l, k) =>
      this.tags.leaf("P", () => {
        this.drawLine(this.type.wrap(`${k + 1}.`, "bold", item.size, 20)[0]!, MARGIN.left + pad, y - lineHeight(item) * 0.73, { ...item, face: "bold" });
        put(l, item, MARGIN.left + pad + 16);
      }),
    );
    this.y -= h + 6;
  }

  /** The report's opening: a band in the app's ink across the page with what the report is
   * and what it is about, then a strip of facts about how it was made. */
  private cover(title: string, subtitle: string, meta: { label: string; value: string }[]) {
    this.covered = true;
    const inner = this.width - 70;
    // On one line where a slightly smaller size does it (the demo's longer title), else wrapped.
    let size = this.look.coverTitle.size;
    while (size > COVER_TITLE_LEAST && this.type.width(title, "bold", size) > inner) size -= 0.5;
    if (this.type.width(title, "bold", size) > inner) size = this.look.coverTitle.size;
    const titleStyle: Style = { ...this.look.coverTitle, size };
    const titles = this.type.wrap(title, "bold", size, inner);
    const subs = this.type.wrap(subtitle, "regular", this.look.coverSub.size, inner);
    const bandH = 28 + lineHeight(this.look.coverKicker) + titles.length * size * 1.2 + 6 + subs.length * lineHeight(this.look.coverSub) + 14;
    const top = this.ph;
    this.rect(0, top - bandH, this.pw, bandH, INK);
    this.rect(0, top - bandH - 3, this.pw, 3, TRAIL);
    // The mark: a trail of three points.
    const mx = this.pw - MARGIN.right - 46;
    const my = top - 48;
    const dots: [number, number, number][] = [
      [0, 0, 4.5],
      [20, -12, 3.5],
      [42, -4, 6],
    ];
    this.page.drawLine({ start: { x: mx, y: my }, end: { x: mx + 20, y: my - 12 }, thickness: 1.4, color: rgb(0.44, 0.69, 0.82) });
    this.page.drawLine({ start: { x: mx + 20, y: my - 12 }, end: { x: mx + 42, y: my - 4 }, thickness: 1.4, color: rgb(0.44, 0.69, 0.82) });
    dots.forEach(([dx, dy, r], i) => this.page.drawCircle({ x: mx + dx, y: my + dy, size: r, color: i === 2 ? rgb(0.94, 0.65, 0.24) : rgb(0.44, 0.69, 0.82) }));
    let y = top - 28;
    y -= lineHeight(this.look.coverKicker);
    this.drawLine(this.type.wrap("OpenChainTrail", "bold", this.look.coverKicker.size, inner)[0]!, MARGIN.left, y + 3, this.look.coverKicker);
    this.tags.leaf("H1", () => {
      for (const l of titles) {
        y -= size * 1.2;
        this.drawLine(l, MARGIN.left, y + 5, titleStyle);
      }
    });
    y -= 6;
    this.tags.leaf("P", () => {
      for (const l of subs) {
        y -= lineHeight(this.look.coverSub);
        this.drawLine(l, MARGIN.left, y + 3, this.look.coverSub);
      }
    });
    this.y = top - bandH - 3;
    if (meta.length > 0) {
      const colW = this.width / meta.length;
      const cells = meta.map((m) => ({
        label: this.type.wrap(m.label.toUpperCase(), "bold", this.look.metaLabel.size, colW - 10),
        value: this.type.wrap(m.value, "bold", this.look.metaValue.size, colW - 10).slice(0, 3),
      }));
      const h = 12 + lineHeight(this.look.metaLabel) + Math.max(...cells.map((x) => x.value.length)) * lineHeight(this.look.metaValue) + 8;
      this.rect(0, this.y - h, this.pw, h, SURFACE);
      this.rule(this.y - h, RULE, 0.6, 0, this.pw);
      cells.forEach((cell, i) => {
        const x = MARGIN.left + i * colW;
        if (i > 0) this.page.drawLine({ start: { x: x - 6, y: this.y - 9 }, end: { x: x - 6, y: this.y - h + 9 }, thickness: 0.5, color: RULE });
        let cy = this.y - 10 - lineHeight(this.look.metaLabel);
        // A fact's name and its value read as one line.
        this.tags.leaf("P", () => {
          if (cell.label[0]) this.drawLine(cell.label[0], x, cy + 2, this.look.metaLabel);
          for (const l of cell.value) {
            cy -= lineHeight(this.look.metaValue);
            this.drawLine(l, x, cy + 2.5, this.look.metaValue);
          }
        });
      });
      this.y -= h;
    }
    this.y -= 10;
  }

  /** Key figures side by side: a tile each, its accent on top, the figure large. */
  private stats(items: { label: string; value: string; detail: string; accent: string; list?: boolean }[]) {
    if (items.length === 0) return;
    const gap = 8;
    const w = (this.width - gap * (items.length - 1)) / items.length;
    const pad = 8;
    const tiles = items.map((it) => {
      // The figure as large as fits on one line, down to a size that still reads; then wrapped.
      let size = 15;
      while (size > 9 && this.type.width(it.value, "bold", size) > w - pad * 2) size -= 0.5;
      const style: Style = { face: "bold", size, color: INK };
      const details = this.type.wrap(it.detail, "regular", this.look.statDetail.size, w - pad * 2);
      return {
        it,
        style,
        label: this.type.wrap(it.label.toUpperCase(), "bold", this.look.statLabel.size, w - pad * 2),
        value: this.type.wrap(it.value, "bold", size, w - pad * 2),
        // A list of names ends after four lines: the bars below name them all. A sentence is
        // never cut (the tile grows): what follows the cut could change what it says.
        details: it.list && details.length > 4 ? [...details.slice(0, 3), ...this.type.wrap("…", "regular", this.look.statDetail.size, w)] : details,
      };
    });
    const heightOf = (t: (typeof tiles)[number]) =>
      3 + pad - 2 + t.label.length * lineHeight(this.look.statLabel) + 3 + t.value.length * t.style.size * 1.22 + 3 + t.details.length * lineHeight(this.look.statDetail) + pad - 3;
    const h = Math.max(...tiles.map(heightOf));
    this.ensure(h);
    const top = this.y;
    tiles.forEach((t, i) => {
      const x = MARGIN.left + i * (w + gap);
      this.rect(x, top - h, w, h, PAPER, RULE);
      this.rect(x, top - 3, w, 3, c(t.it.accent));
      let y = top - 3 - pad + 2;
      // A tile is read as one line: what it counts, the figure, what it says about it.
      this.tags.leaf("P", () => {
        for (const l of t.label) {
          y -= lineHeight(this.look.statLabel);
          this.drawLine(l, x + pad, y + 2, this.look.statLabel);
        }
        y -= 3;
        for (const l of t.value) {
          y -= t.style.size * 1.22;
          this.drawLine(l, x + pad, y + t.style.size * 0.28, t.style);
        }
        y -= 3;
        for (const l of t.details) {
          y -= lineHeight(this.look.statDetail);
          this.drawLine(l, x + pad, y + 2, this.look.statDetail);
        }
      });
    });
    this.y = top - h;
  }

  /** The shares as one strip, then a row per outcome: its colour, its words, a bar as long as
   * its share, the share, and its names. */
  private bars(rows: { label: string; share: string; permille: number; detail: string; tone?: BarTone }[], flow = false, key = 0) {
    const colour = (r: (typeof rows)[number]) => c(BAR_COLOURS[r.tone ?? "exchange"]);
    const sum = rows.reduce((a, r) => a + Math.max(0, r.permille), 0);
    const { swatch, labelW, barW, gap } = BARS;
    const lh = lineHeight(this.look.bold);
    // A few bars stay on one page: the answer is read as a whole, never two rows here and the
    // third over the page. The strip above the rows belongs to them: it never ends a page with its
    // rows over the leaf (the short report's strip stood above empty space).
    const { strip, rows: heights } = this.barsHeights(rows);
    const all = strip + heights.reduce((a, h) => a + h, 0);
    if (all <= BARS_TOGETHER && !flow) this.ensure(all + key);
    else if (strip > 0) this.ensure(strip + heights[0]!);
    if (strip > 0) {
      const h = 12;
      let x = MARGIN.left;
      this.rect(MARGIN.left, this.y - h, this.width, h, BAR_TRACK);
      for (const r of rows) {
        const w = (this.width * Math.max(0, r.permille)) / Math.max(1000, sum);
        if (w <= 0) continue;
        this.rect(x, this.y - h, w, h, colour(r));
        // A hair of paper between two shares.
        if (x > MARGIN.left) this.rect(x - 0.4, this.y - h, 0.8, h, PAPER);
        x += w;
      }
      this.y -= h + 7;
    }
    for (const [k, r] of rows.entries()) {
      const labels = this.type.wrap(r.label, this.look.bold.face, this.look.bold.size, labelW - swatch);
      const names = this.barNames(r.detail);
      // The last row takes the words under the bars with it: a caption never opens a page alone.
      this.ensure(heights[k]! + (k === rows.length - 1 ? key : 0));
      const top = this.y;
      this.y -= lh;
      const base = this.y + lh * 0.26;
      this.rect(MARGIN.left, base - 1, 7, 7, colour(r));
      // A row is read as one line: the outcome, its share, then its names.
      const row = this.tags.add("P");
      this.tags.as(row, () => labels.forEach((l, k) => this.drawLine(l, MARGIN.left + swatch, base - k * lh, this.look.bold)));
      const bx = MARGIN.left + labelW + gap;
      this.rect(bx, base - 1, barW, 7, BAR_TRACK);
      const w = Math.max(r.permille > 0 ? 1.5 : 0, (barW * Math.min(1000, r.permille)) / 1000);
      if (w > 0) this.rect(bx, base - 1, w, 7, colour(r));
      const share = this.type.wrap(r.share, this.look.bold.face, this.look.bold.size, this.width)[0];
      if (share) this.tags.as(row, () => this.drawLine(share, bx + barW + gap, base, this.look.bold));
      this.tags.as(row, () => {
        names.lines.forEach((d, i) => this.drawLine(d, bx + names.x, base - names.down - i * lineHeight(this.look.small), this.look.small));
      });
      this.y = top - heights[k]!;
    }
  }

  /** A row's names: beside its share where they take a line or two there, else under its bar, where a
   * long list has room. */
  private barNames(detail: string): { lines: Line[]; x: number; down: number } {
    const under = this.width - BARS.labelW - BARS.gap;
    if (!detail) return { lines: [], x: NAMES_X, down: 0 };
    const { face, size } = this.look.small;
    const beside = this.type.wrap(detail, face, size, under - NAMES_X);
    return beside.length <= 2 ? { lines: beside, x: NAMES_X, down: 0 } : { lines: this.type.wrap(detail, face, size, under), x: 0, down: lineHeight(this.look.bold) };
  }

  /** How tall `bars` draws its strip and each row (the same measures). */
  private barsHeights(rows: { label: string; permille: number; detail: string }[]): { strip: number; rows: number[] } {
    const { swatch, labelW } = BARS;
    const sum = rows.reduce((a, r) => a + Math.max(0, r.permille), 0);
    return {
      // Beside one outcome that is nearly all of it the strip is one plain bar: it says nothing
      // its row does not, and pushed the last row over the page.
      strip: rows.length > 1 && sum > 0 && rows.every((r) => r.permille < STRIP_WHOLE) ? 19 : 0,
      rows: rows.map((r) => {
        const names = this.barNames(r.detail);
        return Math.max(this.textHeight(r.label, this.look.bold, labelW - swatch), names.down + names.lines.length * lineHeight(this.look.small)) + 5;
      }),
    };
  }

  /** Room for `h` on this page, else a new page, when `h` fits on a page at all. */
  private together(h: number) {
    if (h <= this.ph - MARGIN.top - MARGIN.bottom) this.ensure(h);
  }

  /** The height of a route's key when it is the block that follows (small text), else 0. */
  private keyHeight(b: Block | undefined): number {
    return b?.kind === "text" && b.style === "small" ? this.textHeight(b.text, this.look.small) + 6 : 0;
  }

  /** What the words under the answer's bars take, with the space above them, as drawn: with more
   * than that, a last row went over the page alone where it had room. */
  private underBars(blocks: readonly Block[], at: number): number {
    // Every small line there, not the first alone: a second one opened the next page by itself.
    let h = 0;
    for (let b = blocks[at]; b?.kind === "text" && b.style === "small"; b = blocks[++at]) h += BARS.below + this.textHeight(b.text, this.look.small);
    return h;
  }

  private textHeight(text: string, style: Style, width = this.width): number {
    return this.type.wrap(text, style.face, style.size, width).length * lineHeight(style);
  }

  /** How tall `route` draws a route (the same measures). */
  private routeHeight(title: string, steps: RouteStep[], notes: string[]): number {
    const boxW = 310;
    const pad = 6;
    const bar = 3;
    const textX = MARGIN.left + 22 + 14;
    const width = this.width - (textX - MARGIN.left);
    const box = (p: RouteStep["point"]) =>
      this.textHeight(p.name, this.look.boxName, boxW - pad * 2 - bar) + (p.address ? this.textHeight(p.address, this.look.cellMono, boxW - pad * 2 - bar) : 0) + pad * 2;
    let h = this.textHeight(title, this.look.h3) + 5;
    steps.forEach((step, i) => {
      h += box(step.point);
      if (i === steps.length - 1) return;
      const link = step.link;
      if (!link) {
        h += Math.max(18, this.textHeight(step.gap ?? GAP_TEXT, this.look.small, width) + 6);
        return;
      }
      const th = this.textHeight(`${link.amount} · ${link.what}${link.basis ? ` (${link.basis})` : ""}`, this.look.cellStrong, width) + this.textHeight(`${link.when} · ${link.tx}`, this.look.cellMono, width);
      h += Math.max(30, th + 10);
    });
    for (const n of notes) h += 3 + this.textHeight(n, this.look.small);
    return h;
  }

  /** A route, top to bottom: a box per point, an arrow per transfer with its amount, what it
   * is, when and its transaction; dashed where the step is not wholly an on-chain fact. */
  private route(title: string, steps: RouteStep[], notes: string[]) {
    const boxW = 310;
    const pad = 6;
    const bar = 3;
    const arrowX = MARGIN.left + 22;
    const textX = arrowX + 14;
    const nameStyle = this.look.boxName;
    const addrStyle = this.look.cellMono;
    this.ensure(lineHeight(this.look.h3) * 2 + 40);
    this.paragraph(title, this.look.h3, MARGIN.left, this.width, "H4");
    this.y -= 5;
    steps.forEach((step, i) => {
      const names = this.type.wrap(step.point.name, nameStyle.face, nameStyle.size, boxW - pad * 2 - bar);
      const addrs = step.point.address ? this.type.wrap(step.point.address, addrStyle.face, addrStyle.size, boxW - pad * 2 - bar) : [];
      const h = names.length * lineHeight(nameStyle) + addrs.length * lineHeight(addrStyle) + pad * 2;
      this.ensure(h);
      const top = this.y;
      // The start in the report's ink, the end in its accent, the points between in the trail's.
      const edge = i === 0 ? INK : i === steps.length - 1 ? ROUTE : TRAIL;
      this.rect(MARGIN.left, top - h, boxW, h, i === steps.length - 1 ? c(ROUTE_WASH) : SURFACE, RULE);
      this.rect(MARGIN.left, top - h, bar, h, edge);
      let y = top - pad;
      // A point is read as one line (its name, its address), and so is the move to the next.
      this.tags.leaf("P", () => {
        for (const l of names) {
          y -= lineHeight(nameStyle);
          this.drawLine(l, MARGIN.left + pad + bar, y + lineHeight(nameStyle) * 0.26, nameStyle);
        }
        for (const l of addrs) {
          y -= lineHeight(addrStyle);
          this.drawLine(l, MARGIN.left + pad + bar, y + lineHeight(addrStyle) * 0.26, { ...addrStyle, color: MUTED });
        }
      });
      this.y = top - h;
      if (i === steps.length - 1) return;
      const link = step.link;
      if (!link) {
        // A gap: the next row starts from another point.
        const gapLines = this.type.wrap(step.gap ?? GAP_TEXT, this.look.small.face, this.look.small.size, this.width - (textX - MARGIN.left));
        const gh = Math.max(18, gapLines.length * lineHeight(this.look.small) + 6);
        this.ensure(gh + 30);
        this.page.drawLine({ start: { x: arrowX, y: this.y }, end: { x: arrowX, y: this.y - gh }, thickness: 0.8, color: MUTED, dashArray: [1, 3] });
        this.tags.leaf("P", () => gapLines.forEach((l, k) => this.drawLine(l, textX, this.y - 4 - (k + 1) * lineHeight(this.look.small) + 2, this.look.small)));
        this.y -= gh;
        return;
      }
      const width = this.width - (textX - MARGIN.left);
      const first = this.type.wrap(`${link.amount} · ${link.what}${link.basis ? ` (${link.basis})` : ""}`, this.look.cellStrong.face, this.look.cellStrong.size, width);
      const second = this.type.wrap(`${link.when} · ${link.tx}`, this.look.cellMono.face, this.look.cellMono.size, width);
      const th = first.length * lineHeight(this.look.cellStrong) + second.length * lineHeight(this.look.cellMono);
      const ah = Math.max(30, th + 10);
      // An arrow stays with the box it points to.
      const next = steps[i + 1]!;
      const nextH =
        this.type.wrap(next.point.name, nameStyle.face, nameStyle.size, boxW - pad * 2 - bar).length * lineHeight(nameStyle) +
        (next.point.address ? this.type.wrap(next.point.address, addrStyle.face, addrStyle.size, boxW - pad * 2 - bar).length * lineHeight(addrStyle) : 0) +
        pad * 2;
      this.ensure(ah + nextH);
      const from = this.y;
      const tip = from - ah;
      const color = link.inferred ? MUTED : TRAIL;
      this.page.drawLine({
        start: { x: arrowX, y: from },
        end: { x: arrowX, y: tip + 5 },
        thickness: link.inferred ? 1.1 : 1.6,
        color,
        ...(link.inferred ? { dashArray: [4, 3] } : {}),
      });
      this.page.drawSvgPath("M -3.8 -6.5 L 0 0 L 3.8 -6.5 Z", { x: arrowX, y: tip, color, borderWidth: 0 });
      let ty = from - (ah - th) / 2;
      this.tags.leaf("P", () => {
        // The step's number, on its arrow.
        const mid = (from + tip + 5) / 2;
        this.page.drawCircle({ x: arrowX, y: mid, size: STEP_R, color });
        this.centred(String(link.n), arrowX, mid - STEP_NUMBER.size * 0.35, STEP_NUMBER);
        for (const l of first) {
          ty -= lineHeight(this.look.cellStrong);
          this.drawLine(l, textX, ty + lineHeight(this.look.cellStrong) * 0.26, this.look.cellStrong);
        }
        for (const l of second) {
          ty -= lineHeight(this.look.cellMono);
          this.drawLine(l, textX, ty + lineHeight(this.look.cellMono) * 0.26, { ...this.look.cellMono, color: MUTED });
        }
      });
      this.y = tip;
    });
    for (const n of notes) {
      this.y -= 3;
      this.paragraph(n, this.look.small);
    }
  }

  /** One line of text, centred on `x`. */
  private centred(text: string, x: number, y: number, style: Style, back = false) {
    const line = this.type.wrap(text, style.face, style.size, 10_000)[0];
    if (!line) return;
    if (back) this.rect(x - line.width / 2 - 1.5, y - style.size * 0.28, line.width + 3, style.size * 1.22, PAPER);
    this.drawLine(line, x - line.width / 2, y, style);
  }

  /** The key of a graph: each kind of point drawn, with its shape and colour. Returns its height. */
  private graphKey(kinds: GraphPicture["kinds"], x0: number, top: number, width: number, draw: boolean): number {
    const style = this.look.statDetail;
    let x = x0;
    let y = top;
    const row = 12;
    for (const k of kinds) {
      const w = 14 + this.type.width(k.name, style.face, style.size) + 12;
      if (x + w > x0 + width && x > x0) {
        x = x0;
        y -= row;
      }
      if (draw) {
        this.page.drawSvgPath(k.shape, { x: x + 5, y: y - 6, scale: 0.9, color: c(k.colour), borderWidth: 0 });
        if (k.sign) this.page.drawSvgPath(k.sign, { x: x + 5, y: y - 6, scale: 0.9, borderColor: c("#ffffff"), borderWidth: 1 });
        this.drawLine(this.type.wrap(k.name, style.face, style.size, 10_000)[0]!, x + 14, y - 8.5, style);
      }
      x += w;
    }
    return top - y + row;
  }

  /** The trace's graph, drawn as vectors. Small enough to read on an upright page, it stays in
   * the text; a wide one gets a page of its own, turned on its side. */
  private graphScale(p: GraphPicture): number {
    return graphScaleOf(p);
  }

  /** What a graph on an upright page takes beside its picture: the space over it, its title, its key
   * and the words under it, with room for the line that says some of its words are left out. */
  private graphFixed(p: GraphPicture, caption: string[]): number {
    const words = caption.reduce((a, t) => a + this.textHeight(t, this.look.small) + 3, 0);
    return lineHeight(this.look.h2) + 24 + 30 + this.graphKey(p.kinds, 0, 0, this.width - 20, false) + words + 2 * lineHeight(this.look.small) + 14 + 8;
  }

  /** Whether a graph fits on what is left of this page at a size to read. */
  private fitsUpright(p: GraphPicture, caption: string[]): boolean {
    return (this.y - MARGIN.bottom - this.graphFixed(p, caption)) / p.height >= GRAPH_INLINE;
  }

  private graph(title: string, p: GraphPicture, caption: string[], ordinal: number, turned: boolean, small = 0) {
    // A figure that waited for its page is drawn while other text is open: it is a part of its own.
    this.tags.apart(() => this.graphApart(title, p, caption, ordinal, turned, small));
  }

  private graphApart(title: string, p: GraphPicture, caption: string[], ordinal: number, turned: boolean, small: number) {
    const captionH = (w: number) => caption.reduce((a, t) => a + this.type.wrap(t, this.look.small.face, this.look.small.size, w).length * lineHeight(this.look.small) + 3, 0);
    const pad = 10;
    const titleH = lineHeight(this.look.h2) + 24;
    let scale = this.graphScale(p);
    if (scale > GRAPH_INLINE) scale += small * (GRAPH_INLINE - scale);
    if (turned) {
      this.held = true;
      this.newPage(LANDSCAPE);
      const keyH = this.graphKey(p.kinds, 0, 0, this.width - pad * 2, false);
      const room = this.ph - MARGIN.top - MARGIN.bottom - titleH - keyH - pad * 3 - captionH(this.width) - 8;
      scale = Math.min(1.2, (this.width - pad * 2) / p.width, room / p.height);
    } else {
      // A little smaller where that keeps it on the page it would start on.
      const room = (this.y - MARGIN.bottom - this.graphFixed(p, caption)) / p.height;
      if (room < scale && room >= GRAPH_INLINE) scale = room;
    }
    const amount: Style = { face: "regular", size: Math.max(4, GRAPH_FONT * 0.88 * scale), color: INK };
    const name: Style = { face: "bold", size: Math.max(4.2, GRAPH_FONT * scale), color: INK };
    const rest: Style = { ...name, face: "regular" };
    // The words at the size they print, kept where they cover nothing (ADR-0085): text is never
    // smaller than it can be read, so on a large graph some smaller points' words are left out.
    const words = graphText(p, name.size / scale, amount.size / scale, (text, size, bold) => this.type.width(text, bold ? "bold" : "regular", size * scale) / scale);
    const said =
      words.dropped > 0
        ? [
            ...caption,
            `At this size, the words of ${formatInt(words.dropped)} smaller point${words.dropped === 1 ? "" : "s"} are left out where they would print over others; every point is in the tables.`,
          ]
        : caption;
    const keyH = this.graphKey(p.kinds, 0, 0, this.width - pad * 2, false);
    const h = p.height * scale + pad * 3 + keyH;
    this.space(14);
    this.ensure(titleH + h + said.reduce((a, t) => a + this.type.wrap(t, this.look.small.face, this.look.small.size, this.width).length * lineHeight(this.look.small) + 3, 0));
    this.headingPages[ordinal] = this.pages.length;
    this.paragraph(title, this.look.h2, MARGIN.left, this.width, "H3");
    this.rule(this.y - 2.5, RULE, 0.6);
    this.y -= 10;
    const top = this.y;
    // One picture: its words are its title and what is said under it; every point and transfer
    // is in the report's tables.
    this.tags.figure(this.page, [title, ...said].join(" "), [MARGIN.left, top - h, MARGIN.left + this.width, top], () => this.graphPicture(p, words, scale, top, h, keyH, pad, amount, name, rest));
    this.y = top - h - 5;
    for (const t of said) {
      this.paragraph(t, this.look.small);
      this.y -= 3;
    }
    this.y -= 6;
    this.held = false;
  }

  private graphPicture(p: GraphPicture, words: ReturnType<typeof graphText>, scale: number, top: number, h: number, keyH: number, pad: number, amount: Style, name: Style, rest: Style) {
    this.rect(MARGIN.left, top - h, this.width, h, PAPER, RULE);
    // Centred in its frame.
    const ox = MARGIN.left + (this.width - p.width * scale) / 2;
    const oy = top - pad;
    const X = (x: number) => ox + x * scale;
    const Y = (y: number) => oy - y * scale;
    for (const l of p.lines) {
      this.page.drawSvgPath(l.path, { x: ox, y: oy, scale, borderColor: l.main ? ROUTE : TRAIL, borderWidth: l.width, borderOpacity: 0.85, ...(l.dash ? { borderDashArray: l.dash } : {}) });
      this.page.drawSvgPath(l.head, { x: ox, y: oy, scale, color: l.main ? ROUTE : TRAIL, borderWidth: 0 });
    }
    p.lines.forEach((l, i) => {
      const rows = words.amounts[i] ? amountLines(l.label) : [];
      rows.forEach((text, k) => this.centred(text, X(l.lx), Y(l.ly) - amount.size * 0.3 - (k - (rows.length - 1) / 2) * amountGap(amount.size), amount, true));
    });
    for (const n of p.points) {
      const colour = c(n.colour);
      const at = { x: X(n.x), y: Y(n.y) };
      if (n.ring) this.page.drawSvgPath(n.shape, { ...at, scale: scale * (1 + 9 / n.size), borderColor: INK, borderWidth: 1.1, borderOpacity: 0.7 });
      if (n.outline === "double") this.page.drawSvgPath(n.shape, { ...at, scale: scale * (1 + 7 / n.size), borderColor: colour, borderWidth: 1.1 });
      const seed = n.key === "seed";
      const edge = seed ? ROUTE : n.lead ? INK : colour;
      this.page.drawSvgPath(n.shape, {
        ...at,
        scale,
        color: colour,
        opacity: n.pale ? 0.3 : 1,
        borderColor: edge,
        borderWidth: seed || n.lead ? 2.4 : 1,
        ...(n.outline === "dashed" ? { borderDashArray: [4, 3] } : n.outline === "dotted" ? { borderDashArray: [1.2, 2.4] } : {}),
      });
      if (n.sign) this.page.drawSvgPath(n.sign, { ...at, scale, borderColor: n.pale ? colour : c("#ffffff"), borderWidth: Math.max(1.6, n.size / 12) });
      // On the paper's colour, so a line that passes behind does not cross the words.
      (words.lines[p.points.indexOf(n)] ?? []).forEach((text, k) => this.centred(text, at.x, Y(n.y + n.size / 2 + 5 + (k + 1) * words.gap) + name.size * 0.3, k === 0 ? name : rest, true));
    }
    this.rule(top - h + keyH + pad * 0.8, RULE, 0.5, MARGIN.left + pad, this.width - pad * 2);
    this.graphKey(p.kinds, MARGIN.left + pad, top - h + keyH + pad * 0.3, this.width - pad * 2, true);
  }

  /** A picture, as wide as the text and no taller than half a page. */
  private image(title: string, png: Uint8Array, pw: number, ph: number, caption: string[]) {
    const img = this.images.get(png);
    if (!img || pw <= 0 || ph <= 0) return;
    const scale = Math.min(this.width / pw, 330 / ph);
    const w = pw * scale;
    const h = ph * scale;
    this.ensure(lineHeight(this.look.h3) + h + 40);
    this.paragraph(title, this.look.h3, MARGIN.left, this.width, "H4");
    this.y -= 5;
    const left = MARGIN.left + (this.width - w) / 2;
    this.tags.figure(this.page, [title, ...caption].join(" "), [left, this.y - h, left + w, this.y], () =>
      this.page.drawImage(img, { x: left, y: this.y - h, width: w, height: h }),
    );
    this.y -= h + 5;
    for (const t of caption) {
      this.paragraph(t, this.look.small);
      this.y -= 3;
    }
    this.y -= 6;
  }

  /** The report's parts and the page each starts on. */
  private contents(items: { text: string; level: 1 | 2; ordinal: number }[]) {
    const style = this.look.normal;
    const lh = lineHeight(style) + 2;
    this.space(8);
    this.ensure(lineHeight(this.look.h2) + lh * Math.min(items.length, 4) + 20);
    this.paragraph("Contents", this.look.h2, MARGIN.left, this.width, "H3");
    this.rule(this.y - 2.5, RULE, 0.6);
    this.y -= 9;
    const toc = this.tags.add("TOC");
    for (const it of items) {
      const entry = this.tags.inside(toc, () => this.tags.add("TOCI"));
      const indent = it.level === 2 ? 12 : 0;
      const num = this.known ? String(this.known[it.ordinal] ?? "") : NO_PAGE;
      const numW = this.type.width(num, "bold", style.size);
      const lines = this.type.wrap(it.text, it.level === 1 ? "bold" : "regular", style.size, this.width - indent - numW - 24);
      this.ensure(lh * lines.length);
      this.tags.as(entry, () =>
        lines.forEach((l, k) => {
          this.y -= lh;
          const base = this.y + lh * 0.3;
          this.drawLine(l, MARGIN.left + indent, base, { ...style, face: it.level === 1 ? "bold" : "regular" });
          if (k < lines.length - 1) return;
          const from = MARGIN.left + indent + l.width + 5;
          const to = MARGIN.left + this.width - numW - 5;
          if (to > from) this.page.drawLine({ start: { x: from, y: base + 1 }, end: { x: to, y: base + 1 }, thickness: 0.6, color: RULE, dashArray: [0.6, 2.6] });
          this.drawLine(this.type.wrap(num, "bold", style.size, 10_000)[0] ?? { runs: [], width: 0 }, MARGIN.left + this.width - numW, base, this.look.bold);
        }),
      );
    }
    this.y -= 8;
  }

  /** The two-page report's opening: one narrow band, and under it what it is about where that is a case. */
  private slimCover(title: string, subtitle: string, meta: { label: string; value: string }[]) {
    this.covered = true;
    const h = 40;
    const name: Style = { ...this.look.coverTitle, size: 13 };
    const said: Style = { ...this.look.coverSub, size: 9 };
    this.rect(0, this.ph - h, this.pw, h, INK);
    this.rect(0, this.ph - h - 2.4, this.pw, 2.4, TRAIL);
    const base = this.ph - h / 2 - 4;
    const mark = this.type.wrap("OpenChainTrail", name.face, name.size, this.width)[0]!;
    this.drawLine(mark, MARGIN.left, base, name);
    this.tags.leaf("H1", () => {
      const l = this.type.wrap(`${title} · ${subtitle}`, said.face, said.size, this.width - mark.width - 16)[0]!;
      this.drawLine(l, MARGIN.left + this.width - l.width, base, said);
    });
    this.y = this.ph - h - 12;
    for (const m of meta) this.paragraph(`${m.label}: ${m.value}`, this.look.bold);
  }

  /** The answer: its sentence, the figure under it, one strip of the whole and a row for each place. */
  private answer(b: Extract<Block, { kind: "answer" }>) {
    const { answerFigure, bold, small, normal } = this.look;
    // An answer in several sentences: smaller, so that it stays a headline and no page of one.
    const answer: Style = b.text.length > ANSWER_LONG ? { ...this.look.answer, size: 12.5 } : this.look.answer;
    const [textX, amountW] = [MARGIN.left + 12 + 48, 92];
    const inner = this.width - 12 - 48 - amountW;
        const text = this.type.wrap(b.text, answer.face, answer.size, this.width);
    // A figure is a line; a sentence of several is said in the text's own size.
    const wide = b.figure !== null && b.figure.length > FIGURE_LINE;
    const said = wide ? normal : answerFigure;
    const figure = b.figure ? this.type.wrap(b.figure, said.face, said.size, this.width) : [];
    const [ah, fh, bh, sh] = [lineHeight(answer), lineHeight(said), lineHeight(bold), lineHeight(small)];
    const rows = b.rows.map((r) => {
      const name = this.type.wrap(r.name, bold.face, bold.size, inner);
      const beside = r.detail && name.length === 1 ? this.type.wrap(`, ${r.detail}`, small.face, small.size, 1e6)[0]! : null;
      const fits = beside !== null && name[0]!.width + beside.width <= inner;
      const under = fits || !r.detail ? [] : this.type.wrap(r.detail, small.face, small.size, inner);
      return { r, name, beside: fits ? beside : null, under, h: name.length * bh + under.length * sh + 5 };
    });
    const strip = b.rows.length > 1 ? 16 : 0;
    const all = 6 + text.length * ah + figure.length * fh + 6 + strip + rows.reduce((a, r) => a + r.h, 0);
    this.ensure(all <= PANEL_TOGETHER * 1.5 ? all : 6 + text.length * ah + figure.length * fh + 6 + strip + (rows[0]?.h ?? 0));
    this.space(4);
    const say = (ls: Line[], style: Style, lh: number) =>
      this.tags.leaf("P", () => {
        for (const l of ls) {
          this.y -= lh;
          this.drawLine(l, MARGIN.left, this.y + lh * 0.26, style);
        }
      });
    say(text, answer, ah);
    if (figure.length > 0) say(figure, said, fh);
    this.y -= 6;
    if (strip > 0) {
      const h = 9;
      const sum = Math.max(1000, b.rows.reduce((a, r) => a + Math.max(0, r.permille), 0));
      this.rect(MARGIN.left, this.y - h, this.width, h, BAR_TRACK);
      let x = MARGIN.left;
      for (const r of b.rows) {
        const w = (this.width * Math.max(0, r.permille)) / sum;
        if (w <= 0) continue;
        this.rect(x, this.y - h, w, h, c(BAR_COLOURS[r.tone]));
        if (x > MARGIN.left) this.rect(x - 0.4, this.y - h, 0.8, h, PAPER);
        x += w;
      }
      this.y -= strip;
    }
    for (const { r, name, beside, under, h } of rows) {
      this.ensure(h);
      const top = this.y;
      const base = top - bh + bh * 0.26;
      this.rect(MARGIN.left, base - 0.5, 7, 7, c(BAR_COLOURS[r.tone]));
      // Read as one line: the share, whose it is, then about how much.
      this.tags.as(this.tags.add("P"), () => {
        this.drawLine(this.type.wrap(r.share, bold.face, bold.size, 60)[0]!, MARGIN.left + 12, base, bold);
        name.forEach((l, k) => this.drawLine(l, textX, base - k * bh, bold));
        if (beside) this.drawLine(beside, textX + name[0]!.width, base, small);
        under.forEach((l, k) => this.drawLine(l, textX, top - name.length * bh - (k + 1) * sh + sh * 0.26, small));
        const amount = r.amount ? this.type.wrap(r.amount, normal.face, normal.size, amountW + 40)[0]! : null;
        if (amount) this.drawLine(amount, MARGIN.left + this.width - amount.width, base, normal);
      });
      this.y = top - h;
      this.rule(this.y + 1.5, HAIR, 0.5);
    }
    this.y -= 6;
  }

  /** One thing to know: its line, then its whole words under it, smaller. */
  private point(line: string, text: string) {
    const { bold, small } = this.look;
    const inner = this.width - 12;
    const lines = this.type.wrap(line, bold.face, bold.size, inner).length;
    this.ensure(lines * lineHeight(bold) + (text ? lineHeight(small) * linesAtStart(this.type.wrap(text, small.face, small.size, inner).length) : 0));
    this.page.drawCircle({ x: MARGIN.left + 4, y: this.y - lineHeight(bold) * 0.55, size: 1.5, color: TRAIL });
    this.tags.block("LI", () => {
      const body = this.tags.add("LBody");
      this.tags.as(body, () => {
        this.paragraph(line, bold, MARGIN.left + 12, inner);
        if (text) this.paragraph(text, small, MARGIN.left + 12, inner);
      });
    });
    this.y -= 3;
  }

  /** A place's words laid out, and the room its start needs: all of it where that fits on a page's foot. */
  private placeLaid(b: Extract<Block, { kind: "place" }>) {
    if (b.compact) return { ...this.placeWords(b), start: COMPACT_PLACE };
    return this.placeWords(b);
  }

  /** One like the place before it, on one line: its number, where or what it is, when, and the amount. */
  private compactPlace(b: Extract<Block, { kind: "place" }>) {
    const { bold, small, cellMono } = this.look;
    this.ensure(COMPACT_PLACE);
    this.y -= COMPACT_PLACE;
    const base = this.y + COMPACT_PLACE * 0.34;
    this.tags.leaf("P", () => {
      this.drawLine(this.type.wrap(b.n, "bold", small.size, 20)[0]!, MARGIN.left, base, { ...bold, size: small.size, color: TRAIL });
      let x = MARGIN.left + 20;
      if (b.address) {
        const at = this.type.wrap(b.address, "mono", cellMono.size, this.width)[0]!;
        this.drawLine(at, x, base, cellMono);
        x += at.width + 10;
      }
      const figure = this.type.wrap(b.figure, "bold", small.size, this.width)[0]!;
      const meta = this.type.wrap(b.meta, small.face, small.size, MARGIN.left + this.width - figure.width - 8 - x)[0];
      if (meta) this.drawLine(meta, x, base, small);
      this.drawLine(figure, MARGIN.left + this.width - figure.width, base, { ...bold, size: small.size });
    });
    this.rule(this.y, RULE, 0.5);
  }

  private placeWords(b: Extract<Block, { kind: "place" }>) {
    const { bold, cellMono, small, cell } = this.look;
    // The number of several told together ("14–20") takes more room.
    const numW = Math.max(20, Math.ceil(this.type.wrap(b.n, "bold", bold.size, 90)[0]?.width ?? 0) + 6);
    const inner = this.width - numW;
    const x = MARGIN.left + numW;
    const said: Style = { ...cell, size: 8.4 };
    const id: Style = { ...cellMono, size: cellMono.size + 0.4 };
    const figure = this.type.wrap(b.figure, "bold", bold.size, inner);
    const figureW = Math.max(...figure.map((l) => l.width));
    // A figure in two assets, or one beside a long name, stands on a line of its own.
    const beside = figure.length === 1 && figureW < inner * 0.5;
    const title = this.type.wrap(b.title, "bold", bold.size, beside ? inner - figureW - 12 : inner);
    const address = b.address ? this.type.wrap(b.address, "mono", id.size, inner) : [];
    const meta = this.type.wrap(b.meta, small.face, small.size, inner);
    // The word that says what a line is, then its text: wrapped as one, the word quieter.
    const lines = b.lines.map((l) => {
      const all = this.type.wrap(`${l.label}: ${l.text}`, said.face, said.size, inner);
      return { all, label: `${l.label}:` };
    });
    const [bh, ah, mh, sh] = [lineHeight(bold), lineHeight(id), lineHeight(small), lineHeight(said)];
    const height = (title.length + (beside ? 0 : figure.length)) * bh + address.length * ah + meta.length * mh + lines.reduce((a, l) => a + l.all.length * sh + 1, 0) + 12;
    const start = height <= PLACE_TOGETHER ? height : (title.length + 1) * bh + ah + mh + sh * 2;
    return { bold, small, inner, numW, x, said, id, figure, figureW, beside, title, address, meta, lines, bh, ah, mh, sh, start };
  }

  /** One place of a trace: its number and name with the amount at the right, its address and facts, then what is
   * known of it, line by line. One that fits on a page is never split. */
  private place(b: Extract<Block, { kind: "place" }>) {
    if (b.compact) return this.compactPlace(b);
    const { bold, small, inner, numW, x, said, id, figure, figureW, beside, title, address, meta, lines, bh, ah, mh, sh, start } = this.placeLaid(b);
    this.ensure(start);
    this.tags.block("Div", () => {
      const head = this.tags.add("P");
      this.tags.as(head, () => {
        title.forEach((l, k) => {
          this.y -= bh;
          const base = this.y + bh * 0.26;
          if (k === 0) this.drawLine(this.type.wrap(b.n, "bold", bold.size, numW)[0]!, MARGIN.left, base, { ...bold, color: TRAIL });
          this.drawLine(l, x, base, bold);
          if (k === 0 && beside) this.drawLine(figure[0]!, x + inner - figureW, base, bold);
        });
        if (!beside)
          for (const l of figure) {
            this.y -= bh;
            this.drawLine(l, x, this.y + bh * 0.26, bold);
          }
      });
      const draw = (ls: Line[], style: Style, lh: number, label = "") =>
        this.tags.leaf("P", () =>
          ls.forEach((l, k) => {
            this.ensure(lh);
            this.y -= lh;
            const base = this.y + lh * 0.26;
            if (k > 0 || !label) return this.drawLine(l, x, base, style);
            // Its first line: the word that says what it is, quieter, then the text beside it.
            const text = l.runs.map((r) => r.text).join("");
            const w = this.type.wrap(label, style.face, style.size, inner)[0]!;
            this.drawLine(w, x, base, { ...style, color: MUTED });
            const rest = this.type.runs(text.slice(label.length), style.face, style.size);
            this.drawLine({ runs: rest, width: 0 }, x + w.width, base, style);
          }),
        );
      if (address.length > 0) draw(address, id, ah);
      draw(meta, small, mh);
      for (const l of lines) {
        draw(l.all, said, sh, l.label);
        this.y -= 1;
      }
    });
    this.y -= 5;
    this.rule(this.y, RULE, 0.4);
    this.y -= 7;
  }

  private fields(rows: { label: string; value: string; mono?: boolean }[]) {
    const labelW = 118;
    const gap = 10;
    for (const row of rows) {
      const vStyle = row.mono ? this.look.valueMono : this.look.value;
      const labels = this.type.wrap(row.label, this.look.label.face, this.look.label.size, labelW);
      const values = this.type.wrap(row.value || "–", vStyle.face, vStyle.size, this.width - labelW - gap);
      const lh = Math.max(lineHeight(this.look.label), lineHeight(vStyle));
      // Short rows stay on one page; long ones (a path) continue on the next.
      this.ensure(Math.min(lh * Math.max(labels.length, values.length), lh * 4));
      // A row is read as its name, then its value: the two columns are drawn line by line.
      const [name, value] = [this.tags.add("P"), this.tags.add("P")];
      for (let i = 0; i < Math.max(labels.length, values.length); i += 1) {
        this.ensure(lh);
        this.y -= lh;
        const base = this.y + lh * 0.28;
        const l = labels[i];
        const v = values[i];
        if (l) this.tags.as(name, () => this.drawLine(l, MARGIN.left, base, this.look.label));
        if (v) this.tags.as(value, () => this.drawLine(v, MARGIN.left + labelW + gap, base, vStyle));
      }
      this.y -= 1.8;
      this.rule(this.y, HAIR, 0.4);
      this.y -= 1;
    }
  }

  /** The columns' widths: their own shares, but a number is never cut in two. What its column lacks comes from
   * the columns of ids, which are cut anywhere. */
  private tableWidths(columns: { title: string; width: number; mono?: boolean; strong?: boolean }[], cells: string[][]): number[] {
    const pad = 4;
    const total = columns.reduce((a, col) => a + col.width, 0);
    const widths = columns.map((col) => (col.width / total) * this.width);
    const lacks = columns.map((col, i) => {
      if (col.mono) return 0;
      const style = col.strong ? this.look.cellStrong : this.look.cell;
      const numbers = cells.flatMap((row) => (row[i] ?? "").split(/\s+/).filter((w) => /^[>~≈]?[\d.,]+[;,)]?$/.test(w)));
      return Math.max(0, ...numbers.map((n) => this.type.width(n, style.face, style.size) + pad * 2 + 0.5 - widths[i]!));
    });
    const lack = lacks.reduce((a, x) => a + x, 0);
    const spare = columns.reduce((a, col, i) => a + (col.mono ? widths[i]! : 0), 0);
    // An id's column keeps two thirds of its own width; without that room the table stays as it was.
    if (lack === 0 || lack > spare / 3) return widths;
    return widths.map((w, i) => (columns[i]!.mono ? w - (lack * w) / spare : w + lacks[i]!));
  }

  /** The room a table starts with: its header and its first row (at least three lines of it). */
  private tableStart(columns: { title: string; width: number; mono?: boolean; strong?: boolean }[], rows: string[][]): number {
    const pad = 4;
    const widths = this.tableWidths(columns, rows);
    const lines = (text: string, i: number, style: Style) => this.type.wrap(text, style.face, style.size, widths[i]! - pad * 2).length;
    const head = Math.max(...columns.map((col, i) => lines(col.title, i, this.look.cellHead)));
    const first = Math.max(1, ...columns.map((col, i) => lines(rows[0]?.[i] ?? "", i, col.mono ? this.look.cellMono : col.strong ? this.look.cellStrong : this.look.cell)));
    return (head + Math.min(Math.max(3, first), 24)) * lineHeight(this.look.cell) + pad * 4;
  }

  private table(given: { title: string; width: number; mono?: boolean; right?: boolean; strong?: boolean; under?: boolean }[], rows: string[][], key = 0) {
    const pad = 4;
    // A column printed under its row (a sentence in a narrow column ran over fourteen lines) has no width and
    // no head of its own: its words stand from the second column to the edge, and say themselves what they are.
    const columns = given.filter((col) => !col.under);
    const under = given.findIndex((col) => col.under);
    const widths = this.tableWidths(columns, under < 0 ? rows : rows.map((r) => r.filter((_, i) => i !== under)));
    const xs = widths.map((_, i) => MARGIN.left + widths.slice(0, i).reduce((a, w) => a + w, 0));
    const lh = lineHeight(this.look.cell);
    const cellLines = (text: string, i: number, style: Style) => this.type.wrap(text, style.face, style.size, widths[i]! - pad * 2).map((line) => ({ line, style }));
    const header = columns.map((col, i) => cellLines(col.title, i, this.look.cellHead));
    const headerH = Math.max(...header.map((l) => l.length)) * lh + pad * 2;
    // The header is the table's first row once; said again on a later page it is for the eye.
    let headed: Tag | null = null;
    const drawHeader = () => {
      const again = headed !== null;
      const tr = (headed ??= this.tags.add("TR"));
      this.rect(MARGIN.left, this.y - headerH, this.width, headerH, INK);
      header.forEach((lines, i) => {
        const draw = () =>
          lines.forEach(({ line }, k) => {
            const x = columns[i]!.right ? xs[i]! + widths[i]! - pad - line.width : xs[i]! + pad;
            this.drawLine(line, x, this.y - pad - (k + 1) * lh + lh * 0.28, this.look.cellHead);
          });
        if (again) this.tags.apart(draw);
        else this.tags.as(this.tags.inside(tr, () => this.tags.add("TH")), draw);
      });
      this.y -= headerH;
    };
    const beside = (row: string[]) => columns.map((col, i) => {
      const text = row[i] ?? "";
      const style = col.mono ? this.look.cellMono : this.look.cell;
      if (!col.strong) return { lines: cellLines(text, i, style), right: !!col.right };
      // The name in bold, what says more about it under it, quieter.
      const cut = text.indexOf("\n");
      const head = cut < 0 ? text : text.slice(0, cut);
      return { lines: [...cellLines(head, i, this.look.cellStrong), ...(cut < 0 ? [] : cellLines(text.slice(cut + 1), i, this.look.cellMuted))], right: !!col.right };
    });
    type Cells = { lines: ({ line: Line; style: Style } | null)[]; right: boolean; at: number }[];
    const rowCells = (row: string[]): Cells => {
      const cells: Cells = beside(row).map((cell, at) => ({ ...cell, at }));
      const more = under < 0 ? "" : (row[under] ?? "");
      if (!more) return cells;
      const first = Math.max(1, ...cells.map((cell) => cell.lines.length));
      const wide = this.width - (xs[1]! - MARGIN.left) - pad * 2;
      const lines = this.type.wrap(more, this.look.cellMuted.face, this.look.cellMuted.size, wide).map((line) => ({ line, style: this.look.cellMuted }));
      return [...cells, { lines: [...Array.from({ length: first }, () => null), ...lines], right: false, at: 1 }];
    };
    // The header stays with the first row, never alone at the foot of a page.
    this.ensure(this.tableStart(columns, rows) + (rows.length === 1 ? key : 0));
    drawHeader();
    /** What the rows with empty first cells belong to: said again where they go on on a new page. */
    let belongs: string[] = [];
    rows.forEach((cellsOf, r) => {
      if (cellsOf[0]) belongs = cellsOf;
      let cells = rowCells(cellsOf);
      let height = Math.max(1, ...cells.map((cell) => cell.lines.length));
      const tr = this.tags.add("TR");
      const tds = columns.map(() => this.tags.inside(tr, () => this.tags.add("TD")));
      // A row that fits on a page is never split; a taller one continues on the next.
      // The last one takes the words under the table with it, so that they never open a page alone.
      const below = r === rows.length - 1 ? key : 0;
      if (this.y - (height * lh + pad * 2) - below < MARGIN.bottom && height * lh + pad * 2 + headerH + below < this.ph - MARGIN.top - MARGIN.bottom) {
        this.newPage();
        drawHeader();
        if (!cellsOf[0] && belongs[0]) {
          const row = cellsOf.map((v, i) => v || (i === 0 ? `${belongs[0]!.split("\n")[0]}${columns[0]!.title === "No." ? "" : " (continued)"}` : (belongs[i] ?? "")));
          cells = rowCells(row);
          height = Math.max(1, ...cells.map((cell) => cell.lines.length));
        }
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
        const h = slice * lh + pad * 2;
        // Every second row on a tint: a wide row is read along its band.
        if (r % 2 === 1) this.rect(MARGIN.left, this.y - h, this.width, h, ZEBRA);
        cells.forEach((cell) => {
          const i = cell.at;
          this.tags.as(tds[i]!, () =>
            cell.lines.slice(done, done + slice).forEach((l, k) => {
              if (!l) return;
              const { line, style } = l;
              const x = cell.right ? xs[i]! + widths[i]! - pad - line.width : xs[i]! + pad;
              this.drawLine(line, x, this.y - pad - (k + 1) * lh + lh * 0.28, style);
            }),
          );
        });
        this.y -= h;
        this.rule(this.y, RULE, 0.4);
        done += slice;
      }
    });
  }

  /** Words set apart on a tint with a bar at their left: the investigator's own (a note), the
   * answer, or a warning. */
  private panel(title: string, text: string, tone: { bar: string; wash: string; text: string }, body: Style, flow = false) {
    const bar = 3.5;
    const pad = 8;
    const inner = this.width - bar - pad * 2;
    const titleStyle: Style = { ...this.look.noteTitle, color: c(tone.text) };
    const lines: { line: Line; style: Style }[] = [
      ...(title ? this.type.wrap(title, titleStyle.face, titleStyle.size, inner).map((line) => ({ line, style: titleStyle })) : []),
      ...this.type.wrap(text.trimEnd() || "(empty)", body.face, body.size, inner).map((line) => ({ line, style: body })),
    ];
    // A warning or an answer is read as one: it goes over the page whole, unless it is a long note.
    const all = lines.reduce((a, l) => a + lineHeight(l.style), 0) + pad * 2;
    this.ensure(all <= PANEL_TOGETHER && !flow ? all : Math.min(lines.length, 4) * lineHeight(body) + pad * 2);
    this.y -= 2;
    lines.forEach(({ line, style }, k) => {
      const lh = lineHeight(style);
      const first = k === 0;
      const last = k === lines.length - 1;
      const h = lh + (first ? pad * 0.75 : 0) + (last ? pad * 0.75 : 0);
      this.ensure(h);
      const top = this.y;
      this.rect(MARGIN.left, top - h, this.width, h, c(tone.wash));
      this.rect(MARGIN.left, top - h, bar, h, c(tone.bar));
      const base = top - (first ? pad * 0.75 : 0) - lh + lh * 0.27;
      this.drawLine(line, MARGIN.left + bar + pad, base, style);
      this.y = top - h;
    });
  }

  /** On every page: the running head (after the cover page), the footer line and the page number. */
  furniture(title: string, footer: string) {
    const style = this.look.footer;
    const lh = lineHeight(style);
    const prev = this.page;
    this.pages.forEach((page, i) => {
      const { width: pw, height: ph } = page.getSize();
      const w = pw - MARGIN.left - MARGIN.right;
      this.page = page;
      if (!(i === 0 && this.covered)) {
        const y = ph - 30;
        const brand = this.type.wrap("OpenChainTrail", "bold", this.look.running.size, w)[0]!;
        this.page.drawCircle({ x: MARGIN.left + 3, y: y + 2.6, size: 3, color: TRAIL });
        this.drawLine(brand, MARGIN.left + 10, y, this.look.running);
        const name = this.type.wrap(title, "regular", this.look.running.size, w - brand.width - 30)[0];
        if (name) this.drawLine(name, MARGIN.left + w - name.width, y, { ...this.look.running, face: "regular", color: MUTED });
        page.drawLine({ start: { x: MARGIN.left, y: y - 7 }, end: { x: MARGIN.left + w, y: y - 7 }, thickness: 0.5, color: RULE });
      }
      const num = `Page ${i + 1} of ${this.pages.length}`;
      const numW = this.type.width(num, "bold", style.size);
      const lines = this.type.wrap(footer, style.face, style.size, w - numW - 16).slice(0, 2);
      page.drawLine({ start: { x: MARGIN.left, y: MARGIN.bottom - 14 }, end: { x: MARGIN.left + w, y: MARGIN.bottom - 14 }, thickness: 0.5, color: RULE });
      lines.forEach((line, k) => this.drawLine(line, MARGIN.left, MARGIN.bottom - 26 - k * lh, style));
      this.drawLine(this.type.wrap(num, "bold", style.size, numW + 1)[0]!, MARGIN.left + w - numW, MARGIN.bottom - 26, { ...style, face: "bold", color: INK });
    });
    this.page = prev;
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

/** One layout of the whole report. `known`: the heading pages an earlier one found. */
async function pass(doc: ReportDoc, files: FontFiles, known: number[] | null) {
  const pdf = await PDFDocument.create();
  pdf.registerFontkit(fontkit);
  const faces = {
    regular: await embedPair(pdf, files.regular),
    bold: await embedPair(pdf, files.bold),
    mono: await embedPair(pdf, files.mono),
  };
  const images = new Map<Uint8Array, PDFImage>();
  for (const b of doc.blocks)
    if (b.kind === "image" && !images.has(b.png)) images.set(b.png, b.format === "jpeg" ? await pdf.embedJpg(b.png) : await pdf.embedPng(b.png));
  const type = new Typesetter(faces);
  const layout = new Layout(pdf, type, known, images, doc.tight ? TIGHT : STYLES);
  doc.blocks.forEach((b, i) => layout.block(b, doc.blocks, i));
  layout.flush();
  const escaped = type.escaped;
  if (escaped > 0)
    layout.block({
      kind: "text",
      style: "small",
      text: `${escaped} character${escaped === 1 ? "" : "s"} in this report could not be shown with its fonts and ${escaped === 1 ? "is" : "are"} written as U+ followed by the character's Unicode code point (for example U+4E2D). The app and the case file keep the text exactly as written.`,
    });
  layout.furniture(doc.title, doc.footer);
  layout.tags.finish(pdf);
  return { pdf, escaped, headingPages: layout.headingPages, tags: layout.tags.root };
}

/** The report as PDF bytes, with the number of characters its note says were escaped and the
 * page each heading starts on. */
export async function renderPdfCounted(
  doc: ReportDoc,
  files: FontFiles,
): Promise<{ bytes: Uint8Array; escaped: number; headingPages: number[]; pages: number; tags: Tag }> {
  let made = await pass(doc, files, null);
  // A contents list prints the page of each part: lay the report out once to learn them, then
  // again with them (a page number takes the room its stand-in took, so the pages are the same).
  if (doc.blocks.some((b) => b.kind === "contents")) made = await pass(doc, files, made.headingPages);
  const { pdf, escaped } = made;
  pdf.setTitle(doc.title);
  pdf.setSubject("OpenChainTrail report: leads are leads, not proof");
  pdf.setCreator("OpenChainTrail");
  pdf.setProducer(`OpenChainTrail${doc.appVersion ? ` ${doc.appVersion}` : ""} (pdf-lib)`);
  pdf.setLanguage("en");
  pdf.setCreationDate(doc.generatedAt);
  pdf.setModificationDate(doc.generatedAt);
  return { bytes: await pdf.save(), escaped, headingPages: made.headingPages, pages: pdf.getPageCount(), tags: made.tags };
}
