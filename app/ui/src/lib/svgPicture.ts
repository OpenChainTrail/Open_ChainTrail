// Pictures made in the browser for snips (ADR-0075): a drawn view (an SVG on the page) as a PNG,
// a canvas as PNG bytes, and the part of a picture a crop keeps. Nothing here is sent anywhere.

import type { PictureCrop, PictureFormat } from "../api/types";

/** A picture made here: PNG bytes and their size in pixels. */
export interface MadePicture {
  png: Uint8Array;
  width: number;
  height: number;
}

/** The style properties a drawing's look rests on, written into the copy so it draws the same
 * outside the page's style sheet. */
const KEPT = [
  "fill",
  "fill-opacity",
  "stroke",
  "stroke-width",
  "stroke-opacity",
  "stroke-dasharray",
  "stroke-dashoffset",
  "stroke-linecap",
  "stroke-linejoin",
  "opacity",
  "visibility",
  "display",
  "font-family",
  "font-size",
  "font-weight",
  "font-style",
  "letter-spacing",
  "text-anchor",
  "dominant-baseline",
  "paint-order",
  "color",
  "filter",
  "marker-start",
  "marker-mid",
  "marker-end",
  // Gradients' colours are often a style variable, which a picture on its own cannot read.
  "stop-color",
  "stop-opacity",
  "clip-path",
  "mask",
];

export async function canvasPng(canvas: HTMLCanvasElement): Promise<MadePicture | null> {
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/png"));
  if (!blob) return null;
  return { png: new Uint8Array(await blob.arrayBuffer()), width: canvas.width, height: canvas.height };
}

/** The colour behind an element: its own background, or the first of its parents' that shows. */
export function backgroundOf(el: Element): string {
  for (let e: Element | null = el; e; e = e.parentElement) {
    const c = getComputedStyle(e).backgroundColor;
    if (c && c !== "transparent" && !/rgba\(\s*0,\s*0,\s*0,\s*0\s*\)/.test(c)) return c;
  }
  return "#ffffff";
}

/** A drawn view as a PNG, `scale` times its size on screen, on the colour behind it. */
export async function svgPng(svg: SVGSVGElement, scale = 2): Promise<MadePicture | null> {
  const box = svg.getBoundingClientRect();
  const w = Math.round(box.width);
  const h = Math.round(box.height);
  if (w < 2 || h < 2) return null;
  const copy = svg.cloneNode(true) as SVGSVGElement;
  const from = [svg, ...Array.from(svg.querySelectorAll("*"))];
  const to = [copy, ...Array.from(copy.querySelectorAll("*"))];
  from.forEach((el, i) => {
    const target = to[i] as SVGElement | undefined;
    if (!target) return;
    const cs = getComputedStyle(el);
    const style = KEPT.map((k) => `${k}:${cs.getPropertyValue(k)}`).join(";");
    target.setAttribute("style", style);
    // Motion is not part of a picture.
    target.removeAttribute("class");
  });
  copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  copy.setAttribute("width", String(w));
  copy.setAttribute("height", String(h));
  if (!copy.getAttribute("viewBox")) copy.setAttribute("viewBox", `0 0 ${w} ${h}`);
  const vb = copy.viewBox.baseVal;
  const ground = document.createElementNS("http://www.w3.org/2000/svg", "rect");
  ground.setAttribute("x", String(vb.x));
  ground.setAttribute("y", String(vb.y));
  ground.setAttribute("width", String(vb.width || w));
  ground.setAttribute("height", String(vb.height || h));
  ground.setAttribute("fill", backgroundOf(svg.parentElement ?? svg));
  copy.insertBefore(ground, copy.firstChild);
  const text = new XMLSerializer().serializeToString(copy);
  const url = URL.createObjectURL(new Blob([text], { type: "image/svg+xml" }));
  try {
    const img = new Image();
    img.decoding = "sync";
    await new Promise<void>((done, fail) => {
      img.onload = () => done();
      img.onerror = () => fail(new Error("the drawing could not be read as a picture"));
      img.src = url;
    });
    const canvas = document.createElement("canvas");
    canvas.width = Math.round(w * scale);
    canvas.height = Math.round(h * scale);
    const x = canvas.getContext("2d");
    if (!x) return null;
    x.drawImage(img, 0, 0, canvas.width, canvas.height);
    return await canvasPng(canvas);
  } finally {
    URL.revokeObjectURL(url);
  }
}

/** A data URL's bytes (what Cytoscape's `png()` gives). */
export function dataUrlBytes(url: string): Uint8Array {
  const b64 = url.slice(url.indexOf(",") + 1);
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function mimeOf(format: PictureFormat): string {
  return format === "jpeg" ? "image/jpeg" : "image/png";
}

/** The part of a picture a crop keeps, as a PNG (the file kept is never changed). */
export async function croppedPng(bytes: Uint8Array, format: PictureFormat, crop: PictureCrop): Promise<MadePicture | null> {
  const bitmap = await createImageBitmap(new Blob([bytes as BlobPart], { type: mimeOf(format) }));
  try {
    const canvas = document.createElement("canvas");
    canvas.width = crop.width;
    canvas.height = crop.height;
    const x = canvas.getContext("2d");
    if (!x) return null;
    x.drawImage(bitmap, crop.x, crop.y, crop.width, crop.height, 0, 0, crop.width, crop.height);
    return await canvasPng(canvas);
  } finally {
    bitmap.close();
  }
}
