// A transaction as a picture (ADR-0201): who paid on the left, a card for each place the money went on the
// right, and a line to each, thicker for the larger part. Where the page is narrow the cards stand one under another.

import { type ReactNode, useEffect, useRef, useState } from "react";

export interface FlowTo {
  key: string | number;
  /** Its part of the whole, 0 to 1: how thick its line is. Drawing only. */
  part: number;
  /** Likely the payment: its card and line stand out. */
  main?: boolean;
  body: ReactNode;
}

/** More places than this are a list, not a picture. */
export const FLOW_SHOWN = 6;

const same = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((x, i) => Math.abs(x - b[i]!) < 0.5);

export function PaymentFlow({ from, to }: { from: ReactNode; to: readonly FlowTo[] }) {
  const box = useRef<HTMLDivElement | null>(null);
  /** The height of the whole, the middle of the left card, and of each card on the right. */
  const [at, setAt] = useState<readonly number[]>([]);
  useEffect(() => {
    const el = box.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const measure = () => {
      const top = el.getBoundingClientRect().top;
      const mid = (x: Element) => {
        const r = x.getBoundingClientRect();
        return r.top - top + r.height / 2;
      };
      const next = [el.offsetHeight, mid(el.querySelector(".flow-from")!), ...[...el.querySelectorAll(".flow-to > li")].map(mid)];
      setAt((old) => (same(old, next) ? old : next));
    };
    const seen = new ResizeObserver(measure);
    for (const x of [el, ...el.querySelectorAll(".flow-from, .flow-to > li")]) seen.observe(x);
    return () => seen.disconnect();
  }, [to.length]);
  const [height = 0, start = 0, ...ends] = at;
  return (
    <div className="payment-flow" ref={box}>
      <section className="panel flow-from" aria-label="From">
        {from}
      </section>
      <div className="flow-lines" aria-hidden="true">
      <svg viewBox={`0 0 100 ${Math.max(height, 1)}`} preserveAspectRatio="none">
        {ends.length === to.length &&
          to.map((t, i) => <path key={t.key} className={t.main ? "main" : undefined} d={`M0 ${start}C50 ${start} 50 ${ends[i]} 100 ${ends[i]}`} strokeWidth={Math.max(2, Math.round(10 * Math.min(1, t.part)))} />)}
      </svg>
      </div>
      <ul className="flow-to" aria-label="To">
        {to.map((t) => (
          <li key={t.key} className={`panel${t.main ? " main" : ""}`}>
            {t.body}
          </li>
        ))}
      </ul>
    </div>
  );
}
