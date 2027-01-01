// The board's Export menu, above the views: every file a trace saves, in headed groups by what
// the file is for (ADR-0085), each group's choices under its own actions. First the one
// to hand over (ADR-0089): "Report to hand over", the short report with its facts checked
// (handover.tsx), with the details for page one; then the full reports (PDF, HTML, Excel; the 3D
// picture), Data (JSON, CSV), Evidence (the bundle, with the answers as received and a
// timestamp) and Picture (the graph as a PNG; your pictures). What each saves is in exports.ts.

import { formatInt } from "../../lib/format";
import { addNotesText } from "../../lib/reportAbout";
import { parkedShown } from "../../lib/boardView";
import { SCENE_CHOICE, SCENE_CHOICE_WHY } from "../../lib/scenePref";
import type { Exports } from "./exports";
import { type Handover, HandoverButton } from "./handover";

export const PDF_TITLE = "A report to read and file: what was traced, what it was made with, and every lead with its basis and path";

export function ExportMenu({
  ex,
  handover,
  pictures,
}: {
  ex: Exports;
  handover: Handover;
  /** How many pictures of this trace are kept. */
  pictures: number;
}) {
  const { ref, id, about } = ex;
  // The menu's button takes the focus from the item pressed, which is hidden now.
  const close = () => {
    const menu = ref.current;
    if (menu?.contains(document.activeElement)) menu.querySelector("summary")?.focus();
    menu?.removeAttribute("open");
  };
  return (
    <details
      className="export-menu"
      ref={ref}
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !ref.current?.open) return;
        e.stopPropagation();
        ref.current.removeAttribute("open");
        ref.current.querySelector("summary")?.focus();
      }}
    >
      <summary className="btn" title="Save this trace as a report to read, file or send: PDF, HTML or Excel; the data as JSON or CSV; an evidence bundle; or the graph as a picture">
        Export <span aria-hidden="true">▾</span>
      </summary>
      {/* Grouped by what the file is for, each group's choices under its own actions (ADR-0085). */}
      <div className="export-items" role="group" aria-label="Export" onClick={close}>
        {/* The one to hand over, first and said so (ADR-0089). */}
        <div className="export-group export-handover" role="group" aria-labelledby={`${id}-handover`}>
          <span className="export-head" id={`${id}-handover`}>
            To hand over
          </span>
          <HandoverButton handover={handover} />
          <p className="export-note small muted">Two pages to give them. Its facts are checked first; you can save it without waiting.</p>
          <div className="export-options">
            <button
              type="button"
              className="btn"
              title="A name, a case reference, your own address and what happened, printed on the first page of the reports (PDF, HTML, Excel and the evidence bundle's). Kept on this computer only"
              onClick={() => ex.setAboutOpen(true)}
            >
              {about && Object.values(about).some((x) => x.trim()) ? "Details for page one (given)…" : "Details for page one…"}
            </button>
          </div>
        </div>
        <div className="export-group export-full" role="group" aria-labelledby={`${id}-reports`}>
          <span className="export-head" id={`${id}-reports`}>
            Full reports
          </span>
          <button type="button" className="btn" title={PDF_TITLE} onClick={ex.savePdf}>
            Save full report (PDF)
          </button>
          <button
            type="button"
            className="btn"
            title="The same report as the PDF, as one web page: it opens in any browser, a screen reader reads it, and it loads and runs nothing"
            onClick={ex.saveHtml}
          >
            Save report (HTML)
          </button>
          <button
            type="button"
            className="btn"
            title="An Excel workbook: the report's answer and key figures on its first sheet, then every lead, transfer, small branch and label as tables to sort and filter (amounts as exact text)"
            onClick={ex.saveXlsx}
          >
            Save report (Excel)
          </button>
          <div className="export-options">
            {/* The 3D picture said nothing to its reader; in reports only when chosen. */}
            {parkedShown() && (
              <label className="export-check" title={SCENE_CHOICE_WHY} onClick={(e) => e.stopPropagation()}>
                <input type="checkbox" checked={ex.scene} onChange={(e) => ex.chooseScene(e.target.checked)} />
                {SCENE_CHOICE}
              </label>
            )}
            {ex.notesCount > 0 && (
              <label
                className="export-check"
                title="Your notes on the case, on this trace and on its addresses and transactions. They were written for you, so a report prints them only when this is ticked; it goes for the full reports, the report to hand over and the evidence bundle"
                onClick={(e) => e.stopPropagation()}
              >
                <input type="checkbox" checked={ex.withNotes} onChange={(e) => ex.setWithNotes(e.target.checked)} data-with-notes />
                {addNotesText(ex.notesCount)}
              </label>
            )}
          </div>
        </div>
        <div className="export-group" role="group" aria-labelledby={`${id}-data`}>
          <span className="export-head" id={`${id}-data`}>
            Data
          </span>
          <button type="button" className="btn" onClick={ex.saveJson}>
            Save report (JSON)
          </button>
          <button type="button" className="btn" onClick={ex.saveCsv}>
            Save leads (CSV)
          </button>
        </div>
        <div className="export-group" role="group" aria-labelledby={`${id}-evidence`}>
          <span className="export-head" id={`${id}-evidence`}>
            Evidence
          </span>
          <button
            type="button"
            className="btn"
            title="One ZIP to file or hand over: the PDF report, the result, every fact the trace read, the list of every request sent (time, host, SHA-256 of the answer) and a checksum of each file. The checksums show later that the files were not changed, never that the trace is right"
            onClick={ex.saveBundle}
          >
            Save evidence bundle (ZIP)
          </button>
          <div className="export-options">
            <label
              className="export-check"
              title="Adds to the evidence bundle the answers the data sources sent for the main route's transactions, byte for byte, each named by the SHA-256 its request lists. Held in memory for the newest four traces of this run only; an answer holding a key is never included"
              onClick={(e) => e.stopPropagation()}
            >
              <input type="checkbox" checked={ex.withAnswers} onChange={(e) => ex.setWithAnswers(e.target.checked)} />
              Bundle: add the answers as received
            </label>
            <label
              className="export-check"
              title="Anchors the bundle's fingerprint in Bitcoin through the public OpenTimestamps calendars (a.pool and b.pool.opentimestamps.org): one hash of 32 bytes is sent when you save, the fingerprint hashed with random bytes first, nothing else. The proof is pending for a few hours; the bundle says how to complete and check it"
              onClick={(e) => e.stopPropagation()}
            >
              <input type="checkbox" checked={ex.withStamp} onChange={(e) => ex.setWithStamp(e.target.checked)} />
              Bundle: add a timestamp (sends one hash)
            </label>
          </div>
        </div>
        <div className="export-group" role="group" aria-labelledby={`${id}-picture`}>
          <span className="export-head" id={`${id}-picture`}>
            Picture
          </span>
          <button type="button" className="btn" onClick={ex.savePng}>
            Save graph (PNG)
          </button>
          <div className="export-options">
            <button
              type="button"
              className="btn"
              data-act="your-pictures"
              title="The pictures you took of this trace's views (Snip), in the order the reports print them: put them in another order, leave one out, crop or remove one"
              onClick={() => ex.setPicturesOpen(true)}
            >
              Your pictures ({formatInt(pictures)})…
            </button>
          </div>
        </div>
      </div>
    </details>
  );
}
