// A form over the page (the look of the help sheet, `Shortcuts.tsx`): the focus goes to its first
// field, Tab stays among its controls, Escape or Cancel closes it, and the focus goes back to the
// control that opened it. Used where a form would be cramped in a panel (review 5: the "Save to
// case" form opened below the fold of the results panel).

import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef } from "react";

const STOPS = "input:not(:disabled), select:not(:disabled), textarea:not(:disabled), button:not(:disabled), a[href]";

export function FormSheet({
  title,
  onClose,
  opener,
  className,
  children,
}: {
  title: string;
  onClose: () => void;
  /** Where the focus goes when the sheet closes (the element focused before, if it is gone). */
  opener: HTMLElement | null;
  className?: string;
  children: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const head = useId();

  useEffect(() => {
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    (box.current?.querySelector<HTMLElement>("input:not(:disabled), select:not(:disabled), textarea:not(:disabled)") ?? box.current)?.focus();
    return () => {
      const back = opener?.isConnected ? opener : before;
      back?.focus();
    };
  }, [opener]);

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (e.key !== "Tab" || !box.current) return;
    const stops = [...box.current.querySelectorAll<HTMLElement>(STOPS)];
    const first = stops[0];
    const last = stops[stops.length - 1];
    if (!first || !last) return;
    const at = document.activeElement;
    if (e.shiftKey && (at === first || at === box.current)) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && at === last) {
      e.preventDefault();
      first.focus();
    }
  };

  return (
    <div className="sheet-backdrop">
      <div
        ref={box}
        className={`sheet form-sheet${className ? ` ${className}` : ""}`}
        role="dialog"
        aria-modal="true"
        aria-labelledby={head}
        tabIndex={-1}
        onKeyDown={onKeyDown}
      >
        <div className="sheet-head">
          <h2 id={head}>{title}</h2>
          <button type="button" className="btn subtle" onClick={onClose}>
            Close
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}
