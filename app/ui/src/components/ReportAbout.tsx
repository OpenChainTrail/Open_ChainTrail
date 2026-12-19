// "Details for page one" (review 5, m7; ADR-0068): the person making a report gives a name, a
// reference, their own address and what happened, printed on the first page of every report.
// In a case they are kept in the case file; for a trace outside a case, until ChainTrail
// closes. They are never sent anywhere, and ChainTrail checks none of them.

import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import type { CaseAbout } from "../api/types";
import { ABOUT_FIELDS, ABOUT_LINE_MAX, ABOUT_TEXT_MAX } from "../lib/reportAbout";
import { ErrorBox } from "./bits";

/** Where the details are kept, said beside the form. */
export function aboutKeptText(inCase: boolean): string {
  return inCase
    ? "Kept in this case's file on this computer only, never sent anywhere. Every report on the case prints them on its first page as your words; ChainTrail checks none of them."
    : "Kept only until ChainTrail closes, never sent anywhere (save the trace to a case to keep them with it). Every report you save prints them on its first page as your words; ChainTrail checks none of them.";
}

/** The four fields, every one optional. */
export function AboutFields({ value, onChange, disabled }: { value: CaseAbout; onChange: (a: CaseAbout) => void; disabled?: boolean }) {
  const id = useId();
  return (
    <div className="about-fields">
      {ABOUT_FIELDS.map((f) => (
        <label key={f.key} className="field" htmlFor={`${id}-${f.key}`}>
          <span>
            {f.label} (optional)
          </span>
          {f.key === "what_happened" ? (
            <textarea
              id={`${id}-${f.key}`}
              rows={3}
              maxLength={ABOUT_TEXT_MAX}
              value={value[f.key]}
              placeholder={f.hint}
              disabled={disabled}
              onChange={(e) => onChange({ ...value, [f.key]: e.target.value })}
            />
          ) : (
            <input
              id={`${id}-${f.key}`}
              type="text"
              maxLength={ABOUT_LINE_MAX}
              value={value[f.key]}
              placeholder={f.hint}
              spellCheck={f.key !== "own_address"}
              className={f.key === "own_address" ? "mono" : undefined}
              disabled={disabled}
              onChange={(e) => onChange({ ...value, [f.key]: e.target.value.replace(/[\r\n]+/g, " ") })}
            />
          )}
        </label>
      ))}
    </div>
  );
}

/** The form over the page, from a trace's Export menu. `save` keeps the details where they
 * belong (the case file, or this window) and may fail; the sheet stays open then. */
export function AboutSheet({
  initial,
  inCase,
  save,
  onClose,
  opener,
}: {
  initial: CaseAbout;
  inCase: boolean;
  save: (a: CaseAbout) => Promise<void>;
  onClose: () => void;
  opener: HTMLElement | null;
}) {
  const box = useRef<HTMLDivElement>(null);
  const title = useId();
  const [value, setValue] = useState(initial);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  // The focus goes to the first field, and back to the opener on the way out (the Export
  // menu's button: the item that opened the sheet is in the menu, closed by then).
  useEffect(() => {
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    box.current?.querySelector<HTMLElement>("input, textarea")?.focus();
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
    // Tab stays among the sheet's own controls.
    const stops = [...box.current.querySelectorAll<HTMLElement>("input, textarea, button:not(:disabled)")];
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

  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      await save(value);
      onClose();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="sheet-backdrop">
      <div ref={box} className="sheet about-sheet" role="dialog" aria-modal="true" aria-labelledby={title} tabIndex={-1} onKeyDown={onKeyDown}>
        <div className="sheet-head">
          <h2 id={title}>Details for page one</h2>
          <button type="button" className="btn subtle" onClick={onClose}>
            Close
          </button>
        </div>
        <p className="muted small">{aboutKeptText(inCase)}</p>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <AboutFields value={value} onChange={setValue} disabled={busy} />
          <div className="actions">
            <button type="submit" className="btn primary" disabled={busy}>
              {busy ? "Saving…" : "Keep these details"}
            </button>
            <button type="button" className="btn subtle" disabled={busy} onClick={onClose}>
              Cancel
            </button>
          </div>
          <ErrorBox error={error} />
        </form>
      </div>
    </div>
  );
}
