// A page whose code is read apart from the app's own, so that the others start sooner. It is fetched
// as soon as the window has nothing to do: by the time it is opened it is there, and drawn at once.

import { type ComponentType, Suspense, lazy, useState } from "react";

export function laterPage<P extends object>(load: () => Promise<ComponentType<P>>): { Page: ComponentType<P>; fetch: () => void } {
  let ready: ComponentType<P> | null = null;
  const read = () => load().then((c) => (ready = c));
  const Lazy = lazy(() => read().then((c) => ({ default: c }))) as unknown as ComponentType<P>;
  function Page(props: P) {
    // Chosen once: a page that waited keeps what was typed in it when it is drawn again.
    const [Shown] = useState<ComponentType<P>>(() => ready ?? Lazy);
    return (
      <Suspense fallback={<p role="status">Opening…</p>}>
        <Shown {...props} />
      </Suspense>
    );
  }
  // A failed early read is no news: opening the page reads it again.
  return { Page, fetch: () => void read().catch(() => undefined) };
}

/** Runs once the window has nothing to do (at the latest after two seconds). */
export function whenIdle(run: () => void): () => void {
  if (typeof window.requestIdleCallback !== "function") {
    const t = window.setTimeout(run, 1000);
    return () => window.clearTimeout(t);
  }
  const id = window.requestIdleCallback(run, { timeout: 2000 });
  return () => window.cancelIdleCallback(id);
}
