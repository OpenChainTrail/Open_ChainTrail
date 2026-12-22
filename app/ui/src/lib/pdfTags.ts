// The tags of a PDF report: its structure tree, so that a screen reader finds the headings,
// lists, tables and pictures and reads them in order. `pdf.ts` says what each drawn line
// belongs to; anything drawn outside (rules, tints, the running head, page numbers) is marked
// as an artifact, which a screen reader passes over. Display is unchanged: tags add no ink.

import { type PDFDocument, type PDFObject, type PDFPage, type PDFRef, PDFHexString, PDFName, PDFNumber, PDFOperator, PDFOperatorNames } from "pdf-lib";

/** The standard structure types a report uses. */
export type TagType = "Document" | "H1" | "H2" | "H3" | "H4" | "P" | "Div" | "L" | "LI" | "LBody" | "Table" | "TR" | "TH" | "TD" | "Figure" | "TOC" | "TOCI";

/** Marked content on a page: its number there. */
interface Mark {
  page: number;
  mcid: number;
}

export interface Tag {
  type: TagType;
  parent: Tag | null;
  kids: (Tag | Mark)[];
  /** A picture's words. */
  alt?: string;
  /** A picture's frame on its page: left, bottom, right, top. */
  box?: [number, number, number, number];
}

const isTag = (k: Tag | Mark): k is Tag => "type" in k;

/** Whether anything drawn hangs under it. */
const holds = (t: Tag): boolean => t.kids.some((k) => !isTag(k) || holds(k));

export class Tagger {
  readonly root: Tag = { type: "Document", parent: null, kids: [] };
  /** What new tags go under. */
  private within: Tag = this.root;
  /** What drawn lines belong to, when one tag takes them all. */
  private taking: Tag | null = null;
  /** Marked content open on the page being drawn. */
  private depth = 0;
  private pages: PDFPage[] = [];
  private marks: Tag[][] = [];

  /** A page of the report: what is drawn on it outside any tag is an artifact from now on. */
  watch(page: PDFPage) {
    if (this.pages.includes(page)) return;
    this.pages.push(page);
    this.marks.push([]);
    // Every drawing call of the page writes to its one content stream.
    const stream = (page as unknown as { getContentStream(): { push(...ops: PDFOperator[]): void } }).getContentStream();
    const push = stream.push.bind(stream);
    stream.push = (...ops: PDFOperator[]) => {
      if (this.depth > 0 || ops.length === 0) push(...ops);
      else push(PDFOperator.of(PDFOperatorNames.BeginMarkedContent, [PDFName.of("Artifact")]), ...ops, PDFOperator.of(PDFOperatorNames.EndMarkedContent));
    };
  }

  /** A new tag under the one that holds new tags now. */
  add(type: TagType, more: Pick<Tag, "alt" | "box"> = {}): Tag {
    const tag: Tag = { type, parent: this.within, kids: [], ...more };
    this.within.kids.push(tag);
    return tag;
  }

  /** `draw` with new tags going under `tag`, each line drawn directly a paragraph of its own. */
  inside<T>(tag: Tag, draw: () => T): T {
    const [within, taking] = [this.within, this.taking];
    [this.within, this.taking] = [tag, null];
    try {
      return draw();
    } finally {
      [this.within, this.taking] = [within, taking];
    }
  }

  /** `draw` with every line it draws belonging to `tag`. */
  as<T>(tag: Tag, draw: () => T): T {
    const [within, taking] = [this.within, this.taking];
    [this.within, this.taking] = [tag, tag];
    try {
      return draw();
    } finally {
      [this.within, this.taking] = [within, taking];
    }
  }

  block<T>(type: TagType, draw: () => T): T {
    return this.inside(this.add(type), draw);
  }

  leaf<T>(type: TagType, draw: () => T): T {
    return this.as(this.add(type), draw);
  }

  /** As `leaf`, unless a tag takes the lines already. */
  leafUnlessTaken<T>(type: TagType, draw: () => T): T {
    return this.taking ? draw() : this.leaf(type, draw);
  }

  /** `draw` outside whatever is open: its tags at the top of the tree (a figure that waited for
   * its page is drawn in the middle of other text), its bare lines artifacts (a table's header
   * said again on a new page). */
  apart<T>(draw: () => T): T {
    return this.inside(this.root, draw);
  }

  private marked<T>(page: PDFPage, tag: Tag, draw: () => T): T {
    this.watch(page);
    const at = this.pages.indexOf(page);
    const mcid = this.marks[at]!.length;
    this.marks[at]!.push(tag);
    tag.kids.push({ page: at, mcid });
    this.depth += 1;
    page.pushOperators(PDFOperator.of(PDFOperatorNames.BeginMarkedContentSequence, [PDFName.of(tag.type), `<</MCID ${mcid}>>`]));
    try {
      return draw();
    } finally {
      page.pushOperators(PDFOperator.of(PDFOperatorNames.EndMarkedContent));
      this.depth -= 1;
    }
  }

  /** One drawn line of text: content of the tag that takes lines, else a paragraph under the
   * part being drawn, else (nothing is open: the running head, the footer) an artifact. */
  text(page: PDFPage, draw: () => void) {
    this.watch(page);
    if (this.depth > 0) return draw();
    const tag = this.taking ?? (this.within === this.root ? null : this.add("P"));
    if (!tag) return draw();
    this.marked(page, tag, draw);
  }

  /** A picture drawn by `draw` on one page, with the words that stand for it. */
  figure(page: PDFPage, alt: string, box: [number, number, number, number], draw: () => void) {
    this.marked(page, this.add("Figure", { alt, box }), draw);
  }

  /** Writes the tree into the document. */
  finish(pdf: PDFDocument) {
    const ctx = pdf.context;
    const treeRef = ctx.nextRef();
    const refs = new Map<Tag, PDFRef>();
    const write = (tag: Tag, parent: PDFRef): PDFRef => {
      const ref = ctx.nextRef();
      refs.set(tag, ref);
      const kids: PDFObject[] = tag.kids
        .filter((k) => !isTag(k) || holds(k))
        .map((k) => (isTag(k) ? write(k, ref) : ctx.obj({ Type: "MCR", Pg: this.pages[k.page]!.ref, MCID: k.mcid })));
      const dict = ctx.obj({ Type: "StructElem", S: tag.type, P: parent, K: kids });
      if (tag.alt !== undefined) dict.set(PDFName.of("Alt"), PDFHexString.fromText(tag.alt));
      if (tag.box) dict.set(PDFName.of("A"), ctx.obj({ O: "Layout", Placement: "Block", BBox: tag.box }));
      if (tag.type === "TH") dict.set(PDFName.of("A"), ctx.obj({ O: "Table", Scope: "Column" }));
      ctx.assign(ref, dict);
      return ref;
    };
    const top = write(this.root, treeRef);
    const nums: PDFObject[] = [];
    this.pages.forEach((page, i) => {
      page.node.set(PDFName.of("StructParents"), PDFNumber.of(i));
      page.node.set(PDFName.of("Tabs"), PDFName.of("S"));
      nums.push(PDFNumber.of(i), ctx.register(ctx.obj(this.marks[i]!.map((tag) => refs.get(tag)!))));
    });
    ctx.assign(
      treeRef,
      ctx.obj({ Type: "StructTreeRoot", K: [top], ParentTree: ctx.register(ctx.obj({ Nums: nums })), ParentTreeNextKey: this.pages.length }),
    );
    pdf.catalog.set(PDFName.of("StructTreeRoot"), treeRef);
    pdf.catalog.set(PDFName.of("MarkInfo"), ctx.obj({ Marked: true }));
    pdf.catalog.getOrCreateViewerPreferences().setDisplayDocTitle(true);
  }
}

/** A tag's words for a test: its type, then its kids' in order ("Table(TR(TH TH) TR(TD TD))"). */
export function outline(tag: Tag): string {
  const kids = tag.kids.filter(isTag).filter(holds).map(outline);
  return kids.length > 0 ? `${tag.type}(${kids.join(" ")})` : tag.type;
}
