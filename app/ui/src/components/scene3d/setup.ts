// The scene's set-up (ADR-0054): the renderer on the board's canvas, the camera, the world the
// points and lines are drawn in, and the night sky (stars and three faint clouds, decoration
// only). The colours are read from the page where `.scene` sets them, and read again when the
// theme changes: the night sky in the dark theme, ink on the page in the light one. Everything
// the stage makes for the GPU is kept here, to be given back when the view is put away.

import * as THREE from "three";
import { type DrawnStyle, NODE_STYLES } from "../../lib/meaning";
import { MARK_COLOURS, type MarkColour } from "../../lib/workspace";

export interface Palette {
  ink: string;
  muted: string;
  surface: string;
  trail: string;
  /** The lit route's colour. */
  route: string;
  nodes: Record<DrawnStyle, string>;
  marks: Record<MarkColour, string>;
  /** The night sky (the dark theme, and every report picture): light on black, glowing.
   * Otherwise the light theme's scene: the same shapes and lines as ink on the page's surface. */
  night: boolean;
}

/** The scene's own colours, read where `.scene` sets them. */
function scenePalette(el: Element): Palette {
  const css = getComputedStyle(el);
  const v = (name: string) => css.getPropertyValue(name).trim() || "#888";
  return {
    ink: v("--ink"),
    muted: v("--muted"),
    surface: v("--surface"),
    trail: v("--trail"),
    route: v("--route"),
    night: css.getPropertyValue("--night").trim() === "1",
    marks: Object.fromEntries(MARK_COLOURS.map((c) => [c, v(`--mark-${c}`)])) as Record<MarkColour, string>,
    nodes: Object.fromEntries([...(Object.keys(NODE_STYLES) as DrawnStyle[]), "labelled" as const].map((k) => [k, v(`--n-${k}`)])) as Record<DrawnStyle, string>,
  };
}

/** A soft round glow, white in the middle: tinted per point. */
function glowTexture(): THREE.CanvasTexture {
  const c = document.createElement("canvas");
  c.width = c.height = 128;
  const x = c.getContext("2d");
  if (x) {
    const gr = x.createRadialGradient(64, 64, 0, 64, 64, 64);
    gr.addColorStop(0, "rgba(255,255,255,1)");
    gr.addColorStop(0.18, "rgba(255,255,255,.55)");
    gr.addColorStop(0.45, "rgba(255,255,255,.14)");
    gr.addColorStop(1, "rgba(255,255,255,0)");
    x.fillStyle = gr;
    x.fillRect(0, 0, 128, 128);
  }
  return new THREE.CanvasTexture(c);
}

export interface Setup {
  renderer: THREE.WebGLRenderer;
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  /** What the points, rings and lines are drawn in. */
  world: THREE.Group;
  /** A soft round glow, tinted per point. */
  glow: THREE.CanvasTexture;
  /** The colours in force (read again by `recolour`). */
  pal: Palette;
  /** The page's surface as a colour: what is behind the scene. */
  ground: THREE.Color;
  /** Keeps what has to be given back when the view is put away. */
  own<T extends { dispose(): void }>(x: T): T;
  /** What glows at night (added light); by day the same things are drawn as plain colour. Kept too. */
  glows<T extends THREE.Material>(m: T): T;
  /** Reads the colours again: the ground, the sky, and how what glows is blended. */
  recolour(): void;
  /** Gives back everything kept, and the WebGL context. */
  dispose(): void;
}

export function createSetup(canvas: HTMLCanvasElement): Setup {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(46, 1, 0.5, 6000);
  const world = new THREE.Group();
  scene.add(world);
  const owned: { dispose(): void }[] = [];
  const own = <T extends { dispose(): void }>(x: T): T => {
    owned.push(x);
    return x;
  };
  const pal = scenePalette(canvas);
  const glow = own(glowTexture());
  const glowing: THREE.Material[] = [];
  const glows = <T extends THREE.Material>(m: T): T => {
    glowing.push(m);
    return own(m);
  };
  /** Stars and clouds: the night's decoration only. */
  const sky = new THREE.Group();
  scene.add(sky);
  const ground = new THREE.Color();

  // ---- the sky: stars and three faint clouds, decoration only ----
  {
    const count = 1400;
    const at = new Float32Array(count * 3);
    const tint = new Float32Array(count * 3);
    let seed = 7;
    const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    for (let i = 0; i < count; i++) {
      const u = rnd() * 2 - 1;
      const a = rnd() * Math.PI * 2;
      const r = 1400 + rnd() * 900;
      const q = Math.sqrt(1 - u * u);
      at.set([r * q * Math.cos(a), r * u, r * q * Math.sin(a)], i * 3);
      const b = 0.35 + rnd() * 0.65;
      const t = rnd();
      tint.set([b * (0.7 + 0.3 * t), b * (0.85 + 0.1 * t), b], i * 3);
    }
    const geo = own(new THREE.BufferGeometry());
    geo.setAttribute("position", new THREE.BufferAttribute(at, 3));
    geo.setAttribute("color", new THREE.BufferAttribute(tint, 3));
    sky.add(new THREE.Points(geo, own(new THREE.PointsMaterial({ size: 2.2, sizeAttenuation: false, vertexColors: true, transparent: true, opacity: 0.9, depthWrite: false }))));
    for (const [x, y, z, size, colour, opacity] of [
      [-900, 300, -1500, 2600, 0x1c3f8f, 0.34],
      [1100, -500, -1300, 2200, 0x5a2a8c, 0.22],
      [200, 700, 1500, 2400, 0x0e5a6e, 0.2],
    ] as const) {
      const cloud = new THREE.Sprite(own(new THREE.SpriteMaterial({ map: glow, color: colour, transparent: true, opacity, depthWrite: false, blending: THREE.AdditiveBlending })));
      cloud.position.set(x, y, z);
      cloud.scale.setScalar(size);
      sky.add(cloud);
    }
  }

  const setup: Setup = {
    renderer,
    scene,
    camera,
    world,
    glow,
    pal,
    ground,
    own,
    glows,
    recolour() {
      setup.pal = scenePalette(canvas);
      ground.set(setup.pal.surface);
      scene.background = ground.clone();
      sky.visible = setup.pal.night;
      for (const m of glowing) {
        m.blending = setup.pal.night ? THREE.AdditiveBlending : THREE.NormalBlending;
        m.needsUpdate = true;
      }
    },
    dispose() {
      for (const x of owned) x.dispose();
      // Give the WebGL context back now: dispose() alone leaves it to the collector, and the
      // browser keeps only a few at once.
      renderer.forceContextLoss();
      renderer.dispose();
    },
  };
  return setup;
}
