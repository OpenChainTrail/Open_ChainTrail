// Bits: small lights that travel a picture's lines the way the money moved (ADR-0056, after the
// 3D scene's bits, ADR-0054). Decoration only: a canvas laid over the SVG, hidden from assistive
// technology and never a target of the pointer. Their speed is the same everywhere and states
// nothing. They are drawn only while the view moves: with "reduce motion" set, or when stopped,
// the view leaves them out (ADR-0085).

import { useEffect, useRef } from "react";
import { useTheme } from "../lib/theme";

export interface BitTrack {
  /** The way, in the picture's own pixels, from where the money left to where it arrived. */
  points: [number, number][];
  /** How many bits ride it. */
  count: number;
  /** How far to either side of the way they spread (half a band's width). */
  spread: number;
  /** A CSS colour, or a custom property of the canvas's own style ("--n-exchange"). */
  color: string;
  /** Radius of a bit. */
  size: number;
  /** Drawn fainter (not on the chosen route). */
  dim?: boolean;
}

/** Pixels a bit travels in a second. */
const SPEED = 46;

export function reducedMotion(): boolean {
  return typeof window !== "undefined" && (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false);
}

interface Laid {
  track: BitTrack;
  length: number;
  at: number[];
  /** Each bit: how far along (0 to 1) and how far to the side (-1 to 1). */
  bits: { t: number; side: number }[];
  color: string;
}

function lay(tracks: BitTrack[], style: CSSStyleDeclaration | null): Laid[] {
  // The same picture gives the same bits: no randomness, so a still picture is the same each time.
  let seed = 7;
  const rand = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  return tracks.map((track) => {
    const at = [0];
    for (let i = 1; i < track.points.length; i++) {
      const [ax, ay] = track.points[i - 1]!;
      const [bx, by] = track.points[i]!;
      at.push(at[i - 1]! + Math.hypot(bx - ax, by - ay));
    }
    const color = track.color.startsWith("--") ? style?.getPropertyValue(track.color).trim() || "#5fd4ff" : track.color;
    const bits = Array.from({ length: track.count }, (_, i) => ({ t: (i + rand()) / track.count, side: rand() * 2 - 1 }));
    return { track, length: at.at(-1) ?? 0, at, bits, color };
  });
}

export function FlowBits({ tracks, width, height, still }: { tracks: BitTrack[]; width: number; height: number; still: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null);
  // The colours are read once per drawing: read again when the theme changes.
  const theme = useTheme();
  useEffect(() => {
    const canvas = ref.current;
    const cx = canvas?.getContext("2d");
    if (!canvas || !cx) return;
    const ratio = Math.min(2, window.devicePixelRatio || 1);
    canvas.width = Math.max(1, Math.round(width * ratio));
    canvas.height = Math.max(1, Math.round(height * ratio));
    const css = getComputedStyle(canvas);
    const laid = lay(tracks, css);
    // On the night panel a bit adds its light; on the light theme's panel it is a dot of colour.
    const night = css.getPropertyValue("--night").trim() === "1";
    let frame = 0;
    let last = performance.now();
    const draw = (now: number) => {
      const dt = Math.min(0.06, (now - last) / 1000);
      last = now;
      cx.setTransform(ratio, 0, 0, ratio, 0, 0);
      cx.clearRect(0, 0, width, height);
      cx.globalCompositeOperation = night ? "lighter" : "source-over";
      for (const l of laid) {
        if (l.length <= 0) continue;
        cx.fillStyle = l.color;
        for (const b of l.bits) {
          if (!still) b.t = (b.t + (dt * SPEED) / l.length) % 1;
          const d = b.t * l.length;
          let i = 1;
          while (i < l.at.length - 1 && l.at[i]! < d) i++;
          const [ax, ay] = l.track.points[i - 1]!;
          const [bx, by] = l.track.points[i]!;
          const seg = l.at[i]! - l.at[i - 1]! || 1;
          const f = (d - l.at[i - 1]!) / seg;
          // To the side of the way: across the direction of travel.
          const nx = -(by - ay) / seg;
          const ny = (bx - ax) / seg;
          const x = ax + (bx - ax) * f + nx * b.side * l.track.spread;
          const y = ay + (by - ay) * f + ny * b.side * l.track.spread;
          const fade = (l.track.dim ? 0.25 : 1) * (0.55 + 0.45 * Math.sin(b.t * Math.PI));
          cx.globalAlpha = fade;
          cx.beginPath();
          cx.arc(x, y, l.track.size, 0, 7);
          cx.fill();
          cx.globalAlpha = fade * 0.2;
          cx.beginPath();
          cx.arc(x, y, l.track.size * 3, 0, 7);
          cx.fill();
        }
      }
      cx.globalAlpha = 1;
      if (!still) frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [tracks, width, height, still, theme]);
  return <canvas ref={ref} className="flow-bits" style={{ width, height }} aria-hidden="true" />;
}
