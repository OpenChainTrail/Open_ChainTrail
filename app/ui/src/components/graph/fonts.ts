// The graph's fonts, waited for before it is first drawn.

/** The faces the graph's captions are drawn in. Cytoscape measures a caption once and keeps the
 * measure, so a graph drawn before its fonts are in would keep the wider measures of a stand-in
 * font: captions wrapped onto more lines, and a small graph no longer fits whole. */
const GRAPH_FONTS = ['13px "Atkinson Hyperlegible Next"', '13px "Atkinson Hyperlegible Mono"'];
/** No longer than this is waited for the fonts: then the graph is drawn with what there is. */
const FONT_WAIT_MS = 2000;
let fontsIn: Promise<void> | null = null;
export let fontsAreIn = false;

export function graphFonts(): Promise<void> {
  fontsIn ??= (async () => {
    const fonts = typeof document === "undefined" ? undefined : document.fonts;
    if (fonts) {
      const wait = new Promise<void>((done) => setTimeout(done, FONT_WAIT_MS));
      const loaded = Promise.all(GRAPH_FONTS.map((f) => fonts.load(f))).then(
        () => undefined,
        () => undefined,
      );
      await Promise.race([loaded, wait]);
    }
    fontsAreIn = true;
  })();
  return fontsIn;
}
