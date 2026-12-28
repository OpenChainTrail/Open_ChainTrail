// "Details for page one" (ADR-0068): the person making a report gives a name, a
// reference, their own address and what happened, printed on the first page of every report.
// In a case they are kept in the case file; for a trace outside a case, until ChainTrail
// closes. They are never sent anywhere, and ChainTrail checks none of them.

import { Fragment, useEffect, useId, useState } from "react";
import type { CaseAbout, Chain } from "../api/types";
import { DRAFT_BACK, keepDraft, readDraft } from "../lib/drafts";
import { ABOUT_FIELDS, ABOUT_LINE_MAX, ABOUT_TEXT_MAX, addNotesText, ownAddressNote, sameAbout } from "../lib/reportAbout";
import { ErrorBox } from "./bits";
import { FormSheet } from "./Sheet";

/** Where the details are kept, said beside the form. */
export function aboutKeptText(where: "case" | "trace in case" | "saved copy" | "window"): string {
  if (where === "case")
    return "Kept in this case's file on this computer only, never sent anywhere. The first page of the case report prints them as your words; OpenChainTrail checks none of them. What belongs to one payment goes in that saved trace's own details (its Export menu) and is printed under its answer.";
  if (where === "saved copy")
    return "Kept in the case this trace was saved to, on this computer only, never sent anywhere. Every report you save prints them on its first page as your words; OpenChainTrail checks none of them.";
  return where === "trace in case"
    ? "Kept in this case's file on this computer only, never sent anywhere. The name and the reference are the whole case's; the address and what happened are printed only in this trace's reports. OpenChainTrail checks none of them."
    : "Kept only until OpenChainTrail closes, never sent anywhere (save the trace to a case to keep them with it). Every report you save prints them on its first page as your words; OpenChainTrail checks none of them.";
}

/** The four fields, every one optional. `chain`: the traced payment's, to notice an address of
 * another one. `sender`: the address it came from, asked about while the field is empty. */
export function AboutFields({ value, onChange, disabled, chain, sender }: { value: CaseAbout; onChange: (a: CaseAbout) => void; disabled?: boolean; chain?: Chain; sender?: string | null }) {
  const id = useId();
  const odd = chain ? ownAddressNote(value.own_address, chain) : null;
  return (
    <div className="about-fields">
      {ABOUT_FIELDS.map((f) => (
        <Fragment key={f.key}>
        <label className="field" htmlFor={`${id}-${f.key}`}>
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
              aria-describedby={f.key === "own_address" && odd ? `${id}-odd` : undefined}
              onChange={(e) => onChange({ ...value, [f.key]: e.target.value.replace(/[\r\n]+/g, " ") })}
            />
          )}
          {f.key === "own_address" && odd && (
            <span id={`${id}-odd`} className="small about-odd" role="status">
              {odd}
            </span>
          )}
        </label>
        {f.key === "own_address" && sender && !value.own_address.trim() && (
          <p className="small about-sender">
            The payment came from <span className="mono">{sender}</span>. Is this your own wallet?{" "}
            <button type="button" className="linklike small" disabled={disabled} onClick={() => onChange({ ...value, own_address: sender })} data-own-sender>
              Yes, use it
            </button>{" "}
            <span className="muted">Not if you sent it from an account at an exchange: that wallet is the exchange's.</span>
          </p>
        )}
        </Fragment>
      ))}
    </div>
  );
}

/** The form over the page, from a trace's Export menu. `save` keeps the details where they
 * belong (the case file, or this window) and may fail; the sheet stays open then. */
export function AboutSheet({
  initial,
  inCase,
  savedCopy = false,
  save,
  onClose,
  opener,
  onSkip,
  chain,
  sender = null,
  notes,
  carried = false,
  draftKey,
}: {
  initial: CaseAbout;
  inCase: boolean;
  /** The trace was saved to a case from this window. */
  savedCopy?: boolean;
  save: (a: CaseAbout) => Promise<void>;
  onClose: () => void;
  opener: HTMLElement | null;
  /** Asked before "Report to hand over" is made: the report follows either way, and "Skip"
   * makes it without them. `save` then keeps the details and makes the report. */
  onSkip?: () => void;
  chain: Chain;
  /** The address the payment came from (`senderOffer`). */
  sender?: string | null;
  /** The person's own notes on the trace, printed only when ticked; absent: there are none. */
  notes?: { count: number; on: boolean; set: (on: boolean) => void };
  /** The name and reference it opens with are the last report's (`carriedOver`). */
  carried?: boolean;
  /** Where what is typed is kept until it is saved (`lib/drafts.ts`). */
  draftKey: string;
}) {
  const [draft] = useState(() => readDraft<CaseAbout>(draftKey));
  const [back, setBack] = useState(draft !== null);
  const [value, setValue] = useState(draft ?? initial);
  // Closing the sheet or the page keeps the text for the next time it opens; saving it, "Skip"
  // and "Discard" do not.
  useEffect(() => keepDraft(draftKey, sameAbout(value, initial) ? null : value), [draftKey, value, initial]);
  const leave = (then: () => void) => {
    keepDraft(draftKey, null);
    then();
  };
  const stillCarried = carried && value.name === initial.name && value.reference === initial.reference;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      await save(value);
      keepDraft(draftKey, null);
      if (!onSkip) onClose();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  // The focus goes back to the Export menu's button: the item that opened the sheet is in the
  // menu, closed by then.
  return (
    <FormSheet title={onSkip ? "Before the report: details for its first page" : "Details for page one"} onClose={onClose} opener={opener} className="about-sheet">
      {onSkip && (
        <p>
          Whoever reads the report will want to know who it is for and what happened. All four are optional: fill in what you have, or skip
          them. You can add or change them later under Export, “Details for page one”.
        </p>
      )}
      <p className="muted small">{aboutKeptText(inCase ? "trace in case" : savedCopy ? "saved copy" : "window")}</p>
      {back && !sameAbout(value, initial) && (
        <p className="small draft-back" role="status">
          {DRAFT_BACK}{" "}
          <button type="button" className="linklike small" onClick={() => (setValue(initial), setBack(false))}>
            Discard it
          </button>
        </p>
      )}
      {stillCarried && (
        <p className="about-carried">
          The name and the reference are from your last report.{" "}
          <button type="button" className="linklike" onClick={() => setValue({ ...value, name: "", reference: "" })}>
            Clear them
          </button>{" "}
          if this one is for someone else.
        </p>
      )}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <AboutFields value={value} onChange={setValue} disabled={busy} chain={chain} sender={sender} />
        {notes && (
          <label className="export-check about-notes">
            <input type="checkbox" checked={notes.on} disabled={busy} onChange={(e) => notes.set(e.target.checked)} data-about-notes />
            {addNotesText(notes.count)}
          </label>
        )}
        <div className="actions">
          <button type="submit" className="btn primary" disabled={busy}>
            {busy ? "Saving…" : onSkip ? "Keep these and make the report" : "Keep these details"}
          </button>
          {onSkip ? (
            <button type="button" className="btn" disabled={busy} onClick={() => leave(onSkip)} data-about-skip>
              Skip: make the report without them
            </button>
          ) : (
            <button type="button" className="btn subtle" disabled={busy} onClick={() => leave(onClose)}>
              Cancel
            </button>
          )}
        </div>
        <ErrorBox error={error} />
      </form>
    </FormSheet>
  );
}
