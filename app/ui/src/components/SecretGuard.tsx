// Takes a wallet's recovery phrase or private key out of any one-line box before anything reads
// it (`lib/secretWords.ts`), and says why. It listens for the whole page, so a new box is covered
// the day it is made; a text box that takes addresses says so with `data-takes-ids`.

import { useEffect, useState } from "react";
import { SECRET_TEXT, SECRET_TITLE, withoutSecret } from "../lib/secretWords";

const guarded = (el: EventTarget | null): el is HTMLInputElement | HTMLTextAreaElement =>
  el instanceof HTMLInputElement || (el instanceof HTMLTextAreaElement && el.dataset.takesIds !== undefined);

/** Writes a box React holds the text of: its own setter, so that React sees the change. */
function write(el: HTMLInputElement | HTMLTextAreaElement, text: string) {
  const own = el instanceof HTMLInputElement ? HTMLInputElement.prototype : HTMLTextAreaElement.prototype;
  Object.getOwnPropertyDescriptor(own, "value")!.set!.call(el, text);
}

export function SecretGuard() {
  const [warned, setWarned] = useState(false);
  useEffect(() => {
    // Before any page's own handler: neither the search nor the saved form ever holds it.
    const paste = (e: ClipboardEvent) => {
      const text = e.clipboardData?.getData("text") ?? "";
      // What holds an address too goes in, and is cleaned there.
      if (!guarded(e.target) || withoutSecret(text) === text || withoutSecret(text).trim() !== "") return;
      e.preventDefault();
      setWarned(true);
    };
    const typed = (e: Event) => {
      if (!guarded(e.target)) return;
      // A box of several lines keeps the addresses on the others.
      const kept = withoutSecret(e.target.value);
      if (kept === e.target.value) return;
      write(e.target, kept);
      setWarned(true);
    };
    document.addEventListener("paste", paste, true);
    document.addEventListener("input", typed, true);
    return () => {
      document.removeEventListener("paste", paste, true);
      document.removeEventListener("input", typed, true);
    };
  }, []);
  if (!warned) return null;
  return (
    <div className="search-error" role="alert" data-secret-warning>
      <div className="error">
        <p>
          <strong>{SECRET_TITLE}.</strong> {SECRET_TEXT}
        </p>
        <button type="button" className="btn small" onClick={() => setWarned(false)}>
          I understand
        </button>
      </div>
    </div>
  );
}
