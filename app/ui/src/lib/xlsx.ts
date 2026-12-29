// Writes an Excel workbook (.xlsx, Office Open XML) with no dependency (ADR-0037): the
// sheets' XML, zipped without compression. Only what ChainTrail's exports need: text and
// number cells, a few styles, column widths, a frozen header row with a filter, merged cells,
// row heights for wrapped text and page breaks.
//
// Text is always written as text (an inline string): a cell never holds a formula, so label
// data and notes cannot run in a spreadsheet (the CSV has to prefix them instead), and an
// amount written as text keeps every digit (a spreadsheet number keeps 15). No character is
// dropped: those XML cannot hold are written as their code point ("U+0001"), and a text over
// Excel's limit for a cell is cut with a note that says so.

import { withoutDirection } from "./format";
import { INK, MUTED, PAPER, RULE, SURFACE, SURFACE_2, TONES, TRAIL, type Tone } from "./reportStyle";

/** How a cell looks. The report sheet's (from "title" on) have the PDF's look (`reportStyle.ts`). */
export type CellStyle =
  | "plain"
  | "header"
  | "wrap"
  | "bold"
  | "warn"
  | "title"
  | "heading"
  | "small"
  | "mono"
  | "note"
  | "label"
  | "cell"
  | "cellMono"
  | "figure"
  | "figureLabel"
  | "figureText"
  | "percent"
  | "percentTiny"
  | "percentNearly"
  | "time"
  | `callout-${Tone}`;

export interface CellObject {
  v: string | number;
  style?: CellStyle;
  /** Spans this many columns (merged), counted from its own. */
  span?: number;
}

export type Cell = string | number | null | CellObject;

export interface Sheet {
  /** At most 31 characters, none of []:*?/\ (made so by `safeSheetName`). */
  name: string;
  /** Column widths, in characters (others: 10). */
  widths?: number[];
  rows: Cell[][];
  /** The first row is a header: bold, frozen, with a filter over the table. */
  header?: boolean;
  /** Rows kept in view at the top while the rest scrolls (no filter); `header` freezes its own. */
  freeze?: number;
  /** Rows before which a printed page breaks (0-based row indexes). */
  breaks?: number[];
  /** Printed landscape. Every sheet is printed fitted to the page width (ADR-0089); a table
   * wider than an upright page is printed landscape without being asked (`printsLandscape`). */
  landscape?: boolean;
  /** A page rather than a table: no grid behind it. */
  page?: boolean;
  /** Row heights for wrapped text (a spreadsheet does not always size them itself). */
  fitRows?: boolean;
}

export interface WorkbookMeta {
  title: string;
  created: Date;
}

/** Excel holds at most this many characters in a cell. */
export const CELL_MAX = 32767;

interface Look {
  size?: number;
  bold?: boolean;
  mono?: boolean;
  colour?: string;
  fill?: string;
  /** A rule under the cell, or a bar at its left. */
  under?: { colour: string; medium?: boolean };
  bar?: string;
  wrap?: boolean;
  /** How a number is written: the format's own id (`NUMBER_FORMATS` has those not built in). */
  format?: number;
}

/** A time as this program writes it everywhere, which a spreadsheet sorts as a time. */
const TIME_FORMAT = 164;
/** A share that two decimals would show as nothing, or as the whole, said as `formatShare` says it. */
const TINY = 165;
const NEARLY = 166;
const NUMBER_FORMATS = {
  [TIME_FORMAT]: "yyyy-mm-dd hh:mm",
  [TINY]: "[&lt;0.00005]&quot;&lt;0.01%&quot;;0.00%",
  [NEARLY]: "[&gt;=0.99995]&quot;&gt;99.99%&quot;;0.00%",
};

const callout = (t: Tone): Look => ({ size: 12, bold: true, colour: TONES[t].text, fill: TONES[t].wash, bar: TONES[t].bar, wrap: true });
const HAIRLINE = { colour: RULE };

const LOOKS: Record<CellStyle, Look> = {
  plain: {},
  header: { bold: true, colour: INK, fill: SURFACE_2, under: { colour: MUTED }, wrap: true },
  wrap: { wrap: true },
  bold: { bold: true, wrap: true },
  warn: { bold: true, colour: TONES.bad.text, wrap: true },
  title: { size: 17, bold: true, colour: PAPER, fill: INK, wrap: true },
  heading: { size: 13, bold: true, colour: TRAIL, under: { colour: TRAIL, medium: true }, wrap: true },
  small: { colour: MUTED, wrap: true },
  mono: { size: 10, mono: true, wrap: true },
  note: { fill: SURFACE, bar: TRAIL, wrap: true },
  label: { colour: MUTED, under: HAIRLINE, wrap: true },
  cell: { under: HAIRLINE, wrap: true },
  cellMono: { size: 10, mono: true, under: HAIRLINE, wrap: true },
  figure: { size: 13, bold: true, colour: INK, fill: SURFACE, under: HAIRLINE, wrap: true },
  figureLabel: { colour: MUTED, fill: SURFACE, under: HAIRLINE, wrap: true },
  figureText: { colour: INK, fill: SURFACE, under: HAIRLINE, wrap: true },
  // 10 is the built-in "0.00%".
  percent: { format: 10 },
  percentTiny: { format: TINY },
  percentNearly: { format: NEARLY },
  time: { format: TIME_FORMAT },
  "callout-neutral": callout("neutral"),
  "callout-good": callout("good"),
  "callout-caution": callout("caution"),
  "callout-bad": callout("bad"),
  "callout-info": callout("info"),
};

const STYLE_NAMES = Object.keys(LOOKS) as CellStyle[];
const STYLE_INDEX = Object.fromEntries(STYLE_NAMES.map((n, i) => [n, i])) as Record<CellStyle, number>;

/** Characters XML cannot hold written as code points ("U+0001"); the rest kept. */
export function xmlChars(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length) {
      const d = s.charCodeAt(i + 1);
      if (d >= 0xdc00 && d <= 0xdfff) {
        out += s.slice(i, i + 2);
        i++;
        continue;
      }
    }
    const invalid = (c < 0x20 && c !== 0x09 && c !== 0x0a && c !== 0x0d) || (c >= 0xd800 && c <= 0xdfff) || c === 0xfffe || c === 0xffff;
    out += invalid ? `U+${c.toString(16).toUpperCase().padStart(4, "0")}` : s.charAt(i);
  }
  return out;
}

/** Text as it can stand in XML: escaped, characters XML cannot hold written as code points,
 * and Excel's own escapes ("_x0041_") kept literal. */
export function xmlText(s: string): string {
  const out = xmlChars(withoutDirection(s)).replace(/[&<>"\r]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "\r": "&#13;" })[c]!);
  // A literal "_x0041_" would be read back as "A".
  return out.replace(/_(x[0-9A-Fa-f]{4}_)/g, "_x005F_$1");
}

/** A text that fits a cell: cut, with a note, when it is longer than Excel takes. */
export function fitCell(s: string, more = "the JSON export has it in full"): string {
  if (s.length <= CELL_MAX) return s;
  const tail = (n: number) => ` … (cut here: ${n} more characters; ${more})`;
  let keep = CELL_MAX - tail(s.length).length;
  // Never split a surrogate pair.
  if (keep > 0 && s.charCodeAt(keep - 1) >= 0xd800 && s.charCodeAt(keep - 1) <= 0xdbff) keep--;
  return s.slice(0, keep) + tail(s.length - keep);
}

/** "A", "B", …, "Z", "AA", … for a 0-based column. */
export function columnName(i: number): string {
  let s = "";
  for (let n = i + 1; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + ((n - 1) % 26)) + s;
  return s;
}

/** A sheet name Excel accepts, unique among `taken` (which it is added to). */
export function safeSheetName(name: string, taken: Set<string>): string {
  // The apostrophes are taken off after the cut too: a name may not end with one.
  const base =
    name
      .replace(/[[\]:*?/\\]/g, " ")
      .replace(/^'+|'+$/g, "")
      .trim()
      .slice(0, 31)
      .replace(/'+$/g, "")
      .trim() || "Sheet";
  let out = base;
  for (let k = 2; taken.has(out.toLowerCase()); k++) out = `${base.slice(0, 31 - String(k).length - 1)} ${k}`;
  taken.add(out.toLowerCase());
  return out;
}

function cellOf(c: Cell): CellObject | null {
  if (c === null || c === "") return null;
  return typeof c === "object" ? c : { v: c };
}

/** Lines a text takes in a column this many characters wide (a rough measure). */
function linesIn(text: string, width: number): number {
  const per = Math.max(1, Math.floor(width * 1.1));
  return text.split("\n").reduce((n, line) => n + Math.max(1, Math.ceil(line.length / per)), 0);
}

const LINE_PT = 15;
/** The height a line of this style takes: larger letters take more, and a heading stands apart. */
function linePt(style: CellStyle): number {
  if (style === "title") return 26;
  if (style === "heading") return 21;
  return (LOOKS[style].size ?? 11) > 11 ? 18 : LINE_PT;
}
/** Excel takes rows up to 409 points high. */
const MAX_ROW_PT = 409;

function sheetXml(sheet: Sheet): string {
  const width = (i: number) => sheet.widths?.[i] ?? 10;
  const merges: string[] = [];
  let maxCol = 0;
  const rowsXml = sheet.rows
    .map((row, r) => {
      let height = LINE_PT;
      const cells = row
        .map((raw, col) => {
          const c = cellOf(raw);
          if (!c) return "";
          const ref = `${columnName(col)}${r + 1}`;
          const span = Math.max(1, c.span ?? 1);
          maxCol = Math.max(maxCol, col + span - 1);
          if (span > 1) merges.push(`${ref}:${columnName(col + span - 1)}${r + 1}`);
          const style = sheet.header && r === 0 ? "header" : (c.style ?? "plain");
          const s = STYLE_INDEX[style] ? ` s="${STYLE_INDEX[style]}"` : "";
          if (typeof c.v === "number") {
            if (!Number.isFinite(c.v)) throw new Error(`not a finite number in ${ref}`);
            return `<c r="${ref}"${s}><v>${c.v}</v></c>`;
          }
          // Code points first, so the cut counts the characters the cell will hold.
          const text = fitCell(xmlChars(c.v));
          if (sheet.fitRows && LOOKS[style].wrap) {
            let w = 0;
            for (let k = 0; k < span; k++) w += width(col + k);
            // Larger letters: fewer of them to a line.
            height = Math.max(height, linesIn(text, (w * 11) / (LOOKS[style].size ?? 11)) * linePt(style));
          }
          // A merged cell's rule and fill are each covered cell's own.
          const covered = STYLE_INDEX[style] ? Array.from({ length: span - 1 }, (_, k) => `<c r="${columnName(col + 1 + k)}${r + 1}"${s}/>`).join("") : "";
          return `<c r="${ref}"${s} t="inlineStr"><is><t xml:space="preserve">${xmlText(text)}</t></is></c>${covered}`;
        })
        .join("");
      const ht = sheet.fitRows && height > LINE_PT ? ` ht="${Math.min(MAX_ROW_PT, height)}" customHeight="1"` : "";
      return `<row r="${r + 1}"${ht}>${cells}</row>`;
    })
    .join("");
  const cols = sheet.widths?.length
    ? `<cols>${sheet.widths.map((w, i) => `<col min="${i + 1}" max="${i + 1}" width="${w}" customWidth="1"/>`).join("")}</cols>`
    : "";
  const header = sheet.header && sheet.rows.length > 0;
  const lastCol = columnName(Math.max(0, (sheet.rows[0]?.length ?? 1) - 1));
  const frozen = header ? 1 : Math.max(0, Math.min(sheet.freeze ?? 0, sheet.rows.length));
  const pane = frozen > 0 ? `<pane ySplit="${frozen}" topLeftCell="A${frozen + 1}" activePane="bottomLeft" state="frozen"/><selection pane="bottomLeft" activeCell="A${frozen + 1}" sqref="A${frozen + 1}"/>` : "";
  // Printing (ADR-0089: a trace's workbook printed on 23 pages, its tables cut across them):
  // every sheet fitted to the page width, landscape where it is wide, the header row on every
  // page (`printTitles`), and each page numbered.
  const sheetPr = `<sheetPr><pageSetUpPr fitToPage="1"/></sheetPr>`;
  const dim = `<dimension ref="A1:${columnName(maxCol)}${Math.max(1, sheet.rows.length)}"/>`;
  const filter = header ? `<autoFilter ref="A1:${lastCol}${sheet.rows.length}"/>` : "";
  const merged = merges.length ? `<mergeCells count="${merges.length}">${merges.map((m) => `<mergeCell ref="${m}"/>`).join("")}</mergeCells>` : "";
  const margins = `<pageMargins left="0.5" right="0.5" top="0.6" bottom="0.6" header="0.3" footer="0.3"/>`;
  const setup = `<pageSetup paperSize="9" orientation="${printsLandscape(sheet) ? "landscape" : "portrait"}" fitToWidth="${pagesWide(sheet)}" fitToHeight="0"/>`;
  const footer = `<headerFooter><oddFooter>${xmlText(PAGE_FOOTER)}</oddFooter></headerFooter>`;
  const breaks = (sheet.breaks ?? []).filter((b) => b > 0);
  const rowBreaks = breaks.length
    ? `<rowBreaks count="${breaks.length}" manualBreakCount="${breaks.length}">${breaks.map((b) => `<brk id="${b}" max="16383" man="1"/>`).join("")}</rowBreaks>`
    : "";
  // Amounts are text on purpose: no "number stored as text" marks on them.
  const ignored = `<ignoredErrors><ignoredError sqref="A1:${columnName(Math.max(maxCol, 0))}${Math.max(1, sheet.rows.length)}" numberStoredAsText="1"/></ignoredErrors>`;
  return (
    `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n` +
    `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">` +
    `${sheetPr}${dim}<sheetViews><sheetView${sheet.page ? ` showGridLines="0"` : ""} workbookViewId="0">${pane}</sheetView></sheetViews><sheetFormatPr defaultRowHeight="15"/>${cols}` +
    `<sheetData>${rowsXml}</sheetData>${filter}${merged}${margins}${setup}${footer}${rowBreaks}${ignored}</worksheet>`
  );
}

/** The styles' XML, written from `LOOKS`: a font, a fill and a border for each. */
const STYLES = (() => {
  const argb = (hex: string) => `FF${hex.slice(1).toUpperCase()}`;
  const looks = STYLE_NAMES.map((n) => LOOKS[n]);
  const fonts = looks.map(
    (l) =>
      `<font>${l.bold ? "<b/>" : ""}<sz val="${l.size ?? 11}"/>${l.colour ? `<color rgb="${argb(l.colour)}"/>` : ""}<name val="${l.mono ? "Consolas" : "Calibri"}"/><family val="${l.mono ? 3 : 2}"/></font>`,
  );
  // The first two fills are the format's own.
  const fills = looks.map((l) =>
    l.fill ? `<fill><patternFill patternType="solid"><fgColor rgb="${argb(l.fill)}"/><bgColor indexed="64"/></patternFill></fill>` : `<fill><patternFill patternType="none"/></fill>`,
  );
  const borders = looks.map(
    (l) =>
      `<border>${l.bar ? `<left style="thick"><color rgb="${argb(l.bar)}"/></left>` : "<left/>"}<right/><top/>${l.under ? `<bottom style="${l.under.medium ? "medium" : "thin"}"><color rgb="${argb(l.under.colour)}"/></bottom>` : "<bottom/>"}<diagonal/></border>`,
  );
  const xfs = looks.map(
    (l, i) =>
      `<xf numFmtId="${l.format ?? 0}"${l.format ? ` applyNumberFormat="1"` : ""} fontId="${i}" fillId="${l.fill ? i + 2 : 0}" borderId="${i}" xfId="0"${i ? ` applyFont="1" applyFill="1" applyBorder="1"` : ""}${l.wrap ? ` applyAlignment="1"><alignment vertical="${l === LOOKS.title ? "center" : "top"}" wrapText="1"${l.bar || l === LOOKS.title ? ` horizontal="left" indent="1"` : ""}/></xf>` : "/>"}`,
  );
  return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<numFmts count="${Object.keys(NUMBER_FORMATS).length}">${Object.entries(NUMBER_FORMATS).map(([id, code]) => `<numFmt numFmtId="${id}" formatCode="${code}"/>`).join("")}</numFmts>
<fonts count="${fonts.length}">${fonts.join("")}</fonts>
<fills count="${fills.length + 2}"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>${fills.join("")}</fills>
<borders count="${borders.length}">${borders.join("")}</borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="${xfs.length}">${xfs.join("")}</cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>`;
})();

/** The printed footer: the sheet's name on the left, "Page 2 of 5" on the right. */
const PAGE_FOOTER = "&L&A&RPage &P of &N";

/** Widths, in characters, an upright A4 page prints at its normal size, about. */
const PORTRAIT_CHARS = 100;
/** Widths, in characters, one landscape page takes when fitted (about two thirds of the size,
 * the smallest still read without a glass). */
const LANDSCAPE_FIT_CHARS = 200;

/** A sheet's width in characters, over the columns it uses. */
function sheetChars(sheet: Sheet): number {
  const columns = Math.max(0, ...sheet.rows.map((r) => r.length));
  let chars = 0;
  for (let i = 0; i < columns; i++) chars += sheet.widths?.[i] ?? 10;
  return chars;
}

/** Whether a sheet prints landscape: asked for, or wider than an upright page. */
export function printsLandscape(sheet: Sheet): boolean {
  return sheet.landscape === true || sheetChars(sheet) > PORTRAIT_CHARS;
}

/** Pages across a sheet prints on: one, unless a fitted page would print it too small to read
 * (the data sheets have up to 28 columns); then the first column is printed on each. */
export function pagesWide(sheet: Sheet): number {
  return Math.max(1, Math.ceil(sheetChars(sheet) / LANDSCAPE_FIT_CHARS));
}

/** The rows printed at the top of every page: the header row, or the rows kept in view. */
export function printTitles(sheet: Sheet): number {
  if (sheet.rows.length === 0) return 0;
  return sheet.header ? 1 : Math.max(0, Math.min(sheet.freeze ?? 0, sheet.rows.length));
}

function workbookXml(names: string[], sheets: Sheet[]): string {
  const quoted = (i: number) => `'${xmlText((names[i] ?? "").replace(/'/g, "''"))}'`;
  const defined = sheets
    .map(
      (s, i) =>
        (s.header && s.rows.length > 0
          ? `<definedName name="_xlnm._FilterDatabase" localSheetId="${i}" hidden="1">${quoted(i)}!$A$1:$${columnName(Math.max(0, (s.rows[0]?.length ?? 1) - 1))}$${s.rows.length}</definedName>`
          : "") +
        (printTitles(s) > 0
          ? `<definedName name="_xlnm.Print_Titles" localSheetId="${i}">${pagesWide(s) > 1 ? `${quoted(i)}!$A:$A,` : ""}${quoted(i)}!$1:$${printTitles(s)}</definedName>`
          : ""),
    )
    .join("");
  return (
    `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n` +
    `<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">` +
    `<bookViews><workbookView activeTab="0"/></bookViews><sheets>${names
      .map((n, i) => `<sheet name="${xmlText(n)}" sheetId="${i + 1}" r:id="rId${i + 1}"/>`)
      .join("")}</sheets>${defined ? `<definedNames>${defined}</definedNames>` : ""}</workbook>`
  );
}

function iso(d: Date): string {
  return d.toISOString().replace(/\.\d{3}Z$/, "Z");
}

/** The workbook's files, by path, in the order they are zipped. */
export function workbookFiles(sheets: Sheet[], meta: WorkbookMeta): [string, string][] {
  if (sheets.length === 0) throw new Error("a workbook needs a sheet");
  const taken = new Set<string>();
  const names = sheets.map((s) => safeSheetName(s.name, taken));
  const ct = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>${sheets
    .map((_, i) => `<Override PartName="/xl/worksheets/sheet${i + 1}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>`)
    .join(
      "",
    )}<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/></Types>`;
  const rels = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/></Relationships>`;
  const wbRels = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${sheets
    .map(
      (_, i) =>
        `<Relationship Id="rId${i + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet${i + 1}.xml"/>`,
    )
    .join(
      "",
    )}<Relationship Id="rId${sheets.length + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>`;
  const core = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>${xmlText(meta.title)}</dc:title><dc:creator>OpenChainTrail</dc:creator><dcterms:created xsi:type="dcterms:W3CDTF">${iso(meta.created)}</dcterms:created></cp:coreProperties>`;
  const app = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>OpenChainTrail</Application></Properties>`;
  return [
    ["[Content_Types].xml", ct],
    ["_rels/.rels", rels],
    ["docProps/core.xml", core],
    ["docProps/app.xml", app],
    ["xl/workbook.xml", workbookXml(names, sheets)],
    ["xl/_rels/workbook.xml.rels", wbRels],
    ["xl/styles.xml", STYLES],
    ...sheets.map((s, i): [string, string] => [`xl/worksheets/sheet${i + 1}.xml`, sheetXml(s)]),
  ];
}

// ---- ZIP (stored, no compression) ----------------------------------------------------------

const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();

export function crc32(data: Uint8Array): number {
  let c = 0xffffffff;
  for (const byte of data) c = (CRC_TABLE[(c ^ byte) & 0xff] ?? 0) ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** A ZIP archive of the files, stored as they are (1980-01-01 as every file's time, so the
 * same content gives the same bytes). */
export function zipStored(files: [string, Uint8Array][]): Uint8Array<ArrayBuffer> {
  const enc = new TextEncoder();
  const parts: Uint8Array[] = [];
  const central: Uint8Array[] = [];
  let offset = 0;
  const DOS_DATE = (0 << 9) | (1 << 5) | 1; // 1980-01-01
  for (const [path, data] of files) {
    const name = enc.encode(path);
    const crc = crc32(data);
    const local = new DataView(new ArrayBuffer(30));
    local.setUint32(0, 0x04034b50, true);
    local.setUint16(4, 20, true);
    local.setUint16(6, 0x0800, true); // names in UTF-8
    local.setUint16(8, 0, true); // stored
    local.setUint16(10, 0, true);
    local.setUint16(12, DOS_DATE, true);
    local.setUint32(14, crc, true);
    local.setUint32(18, data.length, true);
    local.setUint32(22, data.length, true);
    local.setUint16(26, name.length, true);
    local.setUint16(28, 0, true);
    const entry = new DataView(new ArrayBuffer(46));
    entry.setUint32(0, 0x02014b50, true);
    entry.setUint16(4, 20, true);
    entry.setUint16(6, 20, true);
    entry.setUint16(8, 0x0800, true);
    entry.setUint16(10, 0, true);
    entry.setUint16(12, 0, true);
    entry.setUint16(14, DOS_DATE, true);
    entry.setUint32(16, crc, true);
    entry.setUint32(20, data.length, true);
    entry.setUint32(24, data.length, true);
    entry.setUint16(28, name.length, true);
    entry.setUint32(42, offset, true);
    parts.push(new Uint8Array(local.buffer), name, data);
    central.push(new Uint8Array(entry.buffer), name);
    offset += 30 + name.length + data.length;
  }
  if (offset > 0xffffffff || files.length > 0xffff) throw new Error("too large for one file");
  const centralSize = central.reduce((n, p) => n + p.length, 0);
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054b50, true);
  end.setUint16(8, files.length, true);
  end.setUint16(10, files.length, true);
  end.setUint32(12, centralSize, true);
  end.setUint32(16, offset, true);
  const all = [...parts, ...central, new Uint8Array(end.buffer)];
  const out = new Uint8Array(all.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of all) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

/** The workbook as the bytes of an .xlsx file. */
export function writeXlsx(sheets: Sheet[], meta: WorkbookMeta): Uint8Array<ArrayBuffer> {
  const enc = new TextEncoder();
  return zipStored(workbookFiles(sheets, meta).map(([p, s]) => [p, enc.encode(s)]));
}

export const XLSX_TYPE = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
