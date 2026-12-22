// The lines and the bits of the scene (ADR-0054). Solid lines are transfers, dashed lines are
// change (our inference) or cross-chain links, as `SceneLine.dashed` says; each is curved over
// its middle and drawn again every frame as the points drift. Bits travel each line from its
// sender to its receiver, more of them on a line that carried more, and a bit arriving makes its
// receiver glow for a moment (`Points.pulse`).

import * as THREE from "three";
import { bitCount } from "../../lib/scene3d";
import type { Setup } from "./setup";
import type { Shared } from "./shared";

/** Pieces a curved line is drawn in, and the points of a bit's tail. */
const PIECES = 12;
const TAIL = 3;

/** How far from the page's colour (0) to its own (1) the faintest line is drawn by day. */
const DAY_LEAST = 0.72;

const BITS_VERTEX = `attribute float aSize; attribute vec3 aColor; varying vec3 vC; uniform float uPx;
void main() { vC = aColor; vec4 mv = modelViewMatrix * vec4(position, 1.); gl_PointSize = aSize <= 0. ? 0. : clamp(aSize * uPx / max(1., -mv.z), 3.5, 64.); gl_Position = projectionMatrix * mv; }`;
// At night a bit adds its light to what is behind it; by day it is a soft dot of its colour.
const BITS_FRAGMENT = `varying vec3 vC; uniform float uNight;
void main() { float d = length(gl_PointCoord - .5) * 2.; float a = max(0., 1. - d); float f = a * a * 1.8 + a * .4; gl_FragColor = uNight > .5 ? vec4(vC * f, 1.) : vec4(vC, min(1., f)); }`;

export interface Links {
  /** Draws every line and bit between the points where they stand this frame (`Shared.pos`).
   * `amber` and `trail`: the colours of the lit route and of the other lines this frame. */
  draw(amber: THREE.Color, trail: THREE.Color): void;
  /** Tells the bits whether they add light (the night) or are drawn as colour (the day). */
  recolour(): void;
}

export function createLinks(setup: Setup, s: Shared, pulse: Float32Array): Links {
  const { world, own, glows, renderer, camera, ground } = setup;
  const { g, big, state } = s;

  // ---- lines: curved, redrawn every frame as the points drift ----
  const linePos = new Float32Array(g.lines.length * PIECES * 6);
  const lineCol = new Float32Array(g.lines.length * PIECES * 6);
  const lineGeo = own(new THREE.BufferGeometry());
  lineGeo.setAttribute("position", new THREE.BufferAttribute(linePos, 3));
  lineGeo.setAttribute("color", new THREE.BufferAttribute(lineCol, 3));
  const links = new THREE.LineSegments(lineGeo, glows(new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending })));
  links.frustumCulled = false;
  world.add(links);
  // WebGL draws a line one pixel wide: enough for light on black, too faint as ink on a light
  // page (ADR-0082: 3:1 or more). By day the same lines are drawn again a pixel to the side
  // and a pixel down, so they are two wide; the night picture, a report's included, is untouched.
  const beside = ([[1, 0], [0, 1]] as const).map(([dx, dy]) => {
    const shift = { value: new THREE.Vector2() };
    const m = own(new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false }));
    m.onBeforeCompile = (shader) => {
      shader.uniforms.uShift = shift;
      shader.vertexShader = `uniform vec2 uShift;\n${shader.vertexShader}`.replace("#include <project_vertex>", "#include <project_vertex>\n\tgl_Position.xy += uShift * gl_Position.w;");
    };
    const twin = new THREE.LineSegments(lineGeo, m);
    twin.frustumCulled = false;
    twin.visible = false;
    world.add(twin);
    return { twin, shift, dx, dy };
  });
  /** The middle each line bends over, kept from drawing the line to placing its bits. */
  const bend = new Float32Array(g.lines.length * 3);

  // ---- bits: they travel each line from its sender to its receiver ----
  interface Bit {
    line: number;
    offset: number;
    last: number;
  }
  const bits: Bit[] = [];
  g.lines.forEach((l, i) => {
    const count = bitCount(l.share);
    for (let q = 0; q < count; q++) bits.push({ line: i, offset: (q / count + i * 0.618) % 1, last: 0 });
  });
  const bitPos = new Float32Array(bits.length * TAIL * 3);
  const bitSize = new Float32Array(bits.length * TAIL);
  const bitCol = new Float32Array(bits.length * TAIL * 3);
  const bitGeo = own(new THREE.BufferGeometry());
  bitGeo.setAttribute("position", new THREE.BufferAttribute(bitPos, 3));
  bitGeo.setAttribute("aSize", new THREE.BufferAttribute(bitSize, 1));
  bitGeo.setAttribute("aColor", new THREE.BufferAttribute(bitCol, 3));
  const bitMat = glows(
    new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, uniforms: { uPx: { value: 600 }, uNight: { value: 1 } }, vertexShader: BITS_VERTEX, fragmentShader: BITS_FRAGMENT }),
  );
  const bitCloud = new THREE.Points(bitGeo, bitMat);
  bitCloud.frustumCulled = false;
  world.add(bitCloud);

  const a = new THREE.Vector3();
  const b = new THREE.Vector3();
  const c = new THREE.Vector3();
  const v = new THREE.Vector3();
  const white = new THREE.Color(1, 1, 1);
  const black = new THREE.Color(0, 0, 0);
  const tint = new THREE.Color();
  /** The point `u` of the way along the curve from `a` over `c` to `b`. */
  const curve = (u: number, out: THREE.Vector3) => {
    const w = 1 - u;
    return out.set(w * w * a.x + 2 * w * u * c.x + u * u * b.x, w * w * a.y + 2 * w * u * c.y + u * u * b.y, w * w * a.z + 2 * w * u * c.z + u * u * b.z);
  };

  return {
    draw(amber, trail) {
      const pal = setup.pal;
      const lit = state.lit;
      for (const t of beside) t.shift.value.set((2 * t.dx) / Math.max(1, s.width), (-2 * t.dy) / Math.max(1, s.height));
      g.lines.forEach((l, i) => {
        s.pointAt(l.source, a);
        s.pointAt(l.target, b);
        c.addVectors(a, b).multiplyScalar(0.5);
        c.y += a.distanceTo(b) * 0.2 + 1.2;
        bend[i * 3] = c.x;
        bend[i * 3 + 1] = c.y;
        bend[i * 3 + 2] = c.z;
        const on = s.lineShown(i);
        const bright = lit ? lit.lines.has(i) : false;
        const strength = !on ? 0 : bright ? 1 : lit ? 0.07 : 0.16 + 0.5 * Math.sqrt(l.share);
        // At night a weaker line is a darker one (it adds less light); by day it is nearer the
        // page's colour, but never so near that it stops reading (`DAY_LEAST`).
        if (pal.night) tint.copy(bright ? amber : trail).multiplyScalar(strength);
        else tint.copy(ground).lerp(bright ? amber : trail, !on ? 0 : Math.min(1, DAY_LEAST + strength * 0.5));
        const gapTint = pal.night ? black : ground;
        let px = a.x;
        let py = a.y;
        let pz = a.z;
        for (let q = 1; q <= PIECES; q++) {
          curve(q / PIECES, v);
          const o = (i * PIECES + q - 1) * 6;
          // By day a piece left out has no length: drawn in the page's colour it would cut
          // through whatever is behind it.
          const none = !pal.night && (!on || (l.dashed && q % 2 === 0));
          linePos[o] = none ? v.x : px;
          linePos[o + 1] = none ? v.y : py;
          linePos[o + 2] = none ? v.z : pz;
          linePos[o + 3] = px = v.x;
          linePos[o + 4] = py = v.y;
          linePos[o + 5] = pz = v.z;
          // A dashed line: every other piece is left out.
          const gapPiece = l.dashed && q % 2 === 0;
          for (let e = 0; e < 2; e++) {
            lineCol[o + e * 3] = gapPiece ? gapTint.r : tint.r;
            lineCol[o + e * 3 + 1] = gapPiece ? gapTint.g : tint.g;
            lineCol[o + e * 3 + 2] = gapPiece ? gapTint.b : tint.b;
          }
        }
      });
      lineGeo.getAttribute("position").needsUpdate = true;
      lineGeo.getAttribute("color").needsUpdate = true;

      bits.forEach((bit, k) => {
        const i = bit.line;
        const l = g.lines[i]!;
        const on = s.lineShown(i);
        const bright = lit ? lit.lines.has(i) : false;
        s.pointAt(l.source, a);
        s.pointAt(l.target, b);
        c.set(bend[i * 3]!, bend[i * 3 + 1]!, bend[i * 3 + 2]!);
        const u = (s.clock * (bright ? 0.42 : 0.26) + bit.offset) % 1;
        // A bit arriving makes its receiver glow for a moment.
        if (u < bit.last && on && s.shown(l.target)) pulse[l.target] = Math.min(1, pulse[l.target]! + (bright ? 0.9 : 0.35));
        bit.last = u;
        const size = (!on ? 0 : bright ? 3.4 : lit ? 0.7 : 1.5 + 1.6 * Math.sqrt(l.share)) * big;
        if (pal.night) tint.copy(bright ? amber : white).lerp(bright ? white : trail, bright ? 0.25 : 0.45).multiplyScalar(lit && !bright ? 0.35 : 1);
        else tint.copy(ground).lerp(bright ? amber : trail, lit && !bright ? DAY_LEAST : 1);
        for (let q = 0; q < TAIL; q++) {
          curve(Math.max(0, u - q * 0.028), v);
          const o = k * TAIL + q;
          const fade = 1 - q * 0.3;
          bitPos[o * 3] = v.x;
          bitPos[o * 3 + 1] = v.y;
          bitPos[o * 3 + 2] = v.z;
          bitSize[o] = size * fade;
          // The tail fades to nothing: to black where light is added, to the ground by day.
          const back = pal.night ? black : ground;
          bitCol[o * 3] = back.r + (tint.r - back.r) * fade;
          bitCol[o * 3 + 1] = back.g + (tint.g - back.g) * fade;
          bitCol[o * 3 + 2] = back.b + (tint.b - back.b) * fade;
        }
      });
      bitGeo.getAttribute("position").needsUpdate = true;
      bitGeo.getAttribute("aSize").needsUpdate = true;
      bitGeo.getAttribute("aColor").needsUpdate = true;
      bitMat.uniforms.uPx!.value = (s.height * renderer.getPixelRatio()) / (2 * Math.tan((camera.fov * Math.PI) / 360));
    },
    recolour() {
      bitMat.uniforms.uNight!.value = setup.pal.night ? 1 : 0;
      for (const t of beside) t.twin.visible = !setup.pal.night;
    },
  };
}
