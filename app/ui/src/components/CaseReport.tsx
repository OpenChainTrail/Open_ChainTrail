// "Report…" on a case page (ADR-0036 stage 5): what to know before the report is made (the
// check, `lib/caseChecks.ts`), which parts go in, and the file to save it as. The check
// points out and lists; it never stops the report or leaves anything out of it.

import { useEffect, useId, useRef, useState } from "react";
import { asServiceError, call } from "../api/client";
import type { CaseAbout, CaseFile } from "../api/types";
import { type CaseCheck, CHECKED, LEVEL_NAMES, byLevel } from "../lib/caseChecks";
import { loadCaseReportData } from "../lib/caseReportData";
import { formatInt } from "../lib/format";
import { caseFreezes } from "../lib/freezeRead";
import { ALL_SECTIONS, ALWAYS_IN_REPORT, LEFT_OUT, OWN_NOTES, REPORT_SECTIONS, type ReportSection } from "../lib/reportSections";
import { EMPTY_ABOUT, sameAbout } from "../lib/reportAbout";
import { parkedShown } from "../lib/boardView";
import { SCENE_CHOICE, SCENE_CHOICE_WHY, sceneInReports, setSceneInReports } from "../lib/scenePref";
import { href } from "../lib/route";
import { ErrorBox, useLoad } from "./bits";
import { caseChanged } from "./CaseNotes";
import { caseDrafts, keepDraft, readDraft } from "../lib/drafts";
import { AboutFields, aboutKeptText } from "./ReportAbout";

const SECTIONS_KEY = "chaintrail-report-parts";

/** Every part but those left out last time (a preference of this window; a part added since is in);
 * the first time, every part but those of `LEFT_OUT`. */
function rememberedSections(): Set<ReportSection> {
  const all = new Set(ALL_SECTIONS);
  let out: unknown = null;
  try {
    out = JSON.parse(window.localStorage.getItem(SECTIONS_KEY) ?? "null");
  } catch {
    // Storage blocked or damaged: as the first time.
  }
  for (const id of Array.isArray(out) ? out : LEFT_OUT) all.delete(id as ReportSection);
  return all;
}

function rememberSections(picked: ReadonlySet<ReportSection>) {
  try {
    window.localStorage.setItem(SECTIONS_KEY, JSON.stringify(REPORT_SECTIONS.filter((s) => !picked.has(s.id)).map((s) => s.id)));
  } catch {
    // Not remembered: the next report starts with every part.
  }
}

/** What a check is about, linked to where it can be looked at: a saved trace's page, or the
 * finding further down this page. */
function About({ file, check }: { file: CaseFile; check: CaseCheck }) {
  const s = check.subject;
  if (s.kind === "trace" && file.traces.some((t) => t.id === s.trace))
    return <a href={href({ page: "ctrace", id: file.id, trace: s.trace })}>{check.about}</a>;
  if (s.kind === "finding")
    return (
      <button
        type="button"
        className="linklike"
        onClick={() => {
          // The finding's heading takes the focus, so a keyboard or a screen reader lands on it too.
          const h = document.getElementById(`finding-${s.finding}`);
          h?.focus();
          h?.scrollIntoView({ block: "center" });
        }}
      >
        {check.about}
      </button>
    );
  return <>{check.about}</>;
}

export function CaseReportPanel({ file, onClose }: { file: CaseFile; onClose: () => void }) {
  const head = useId();
  const aboutDraft = `${caseDrafts(file.id)}about`;
  const [again, setAgain] = useState(0);
  // Read again when the case changes (a finding edited, a trace removed: the file itself is the
  // signal, since two changes in one second leave its time as it was) or on request ("Verify
  // facts" on a saved trace changes the activity log, not the case file).
  const data = useLoad(() => loadCaseReportData(file), [file, again]);
  const [picked, setPicked] = useState<Set<ReportSection>>(rememberedSections);
  const [note, setNote] = useState("");
  // The details for the report's first page (ADR-0068), kept in the case file when it is saved.
  const [about, setAbout] = useState<CaseAbout>(() => readDraft<CaseAbout>(aboutDraft) ?? file.about ?? EMPTY_ABOUT);
  useEffect(() => keepDraft(aboutDraft, sameAbout(about, file.about) ? null : about), [aboutDraft, about, file.about]);
  const [scene, setScene] = useState(sceneInReports);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    panel.current?.focus();
  }, []);

  const toggle = (id: ReportSection, on: boolean) => {
    const next = new Set(picked);
    if (on) next.add(id);
    else next.delete(id);
    setPicked(next);
    rememberSections(next);
  };
  const toggleAll = (ids: ReadonlySet<ReportSection>) => {
    const next = new Set([...picked, ...ids]);
    setPicked(next);
    rememberSections(next);
  };
  /** The person's own notes that no ticked part prints. */
  const unprinted =
    (picked.has("notes") || !file.notes.trim() ? 0 : 1) +
    (picked.has("item_notes") ? 0 : file.traces.filter((t) => t.note.trim()).length + file.annotations.length);
  const save = async (format: "pdf" | "html" | "xlsx") => {
    if (!data.data) return;
    setError(null);
    setBusy(true);
    setNote("Making the report…");
    try {
      // All parts: the report need not say that any was left out.
      const sections = picked.size === ALL_SECTIONS.size ? undefined : picked;
      // Changed details are kept in the case first, so the report and the case say the same.
      let f = file;
      if (!sameAbout(about, file.about)) {
        f = await call("case_update", { id: file.id, about });
        caseChanged(f);
      }
      // What the addresses paid hold is read now, for the report (ADR-0084): it changes within minutes.
      const read = { ...data.data, freezes: await caseFreezes(data.data.traces) };
      if (format === "pdf") {
        const { exportCasePdf } = await import("../lib/pdfExport");
        setNote(await exportCasePdf(f, read, sections));
      } else if (format === "html") {
        const { exportCaseHtml } = await import("../lib/htmlExport");
        setNote(await exportCaseHtml(f, read, sections));
      } else {
        const { exportCaseXlsx } = await import("../lib/xlsxExport");
        setNote(await exportCaseXlsx(f, read, sections));
      }
    } catch (e) {
      setNote("");
      setError(asServiceError(e));
    } finally {
      setBusy(false);
    }
  };

  const checks = data.data?.checks ?? [];
  const left = REPORT_SECTIONS.filter((s) => !picked.has(s.id));
  return (
    <section className="panel report-panel" aria-labelledby={head} tabIndex={-1} ref={panel}>
      <div className="panel-head" style={{ marginBottom: 0 }}>
        <h2 id={head}>Report on this case</h2>
        <button type="button" className="btn subtle" onClick={onClose}>
          Close
        </button>
      </div>

      <div className="report-step">
        <h3>1. Before you make it</h3>
        {data.loading ? (
          <p className="muted" role="status">
            Checking the case…
          </p>
        ) : data.error ? (
          <ErrorBox error={data.error} />
        ) : (
          <div className="report-checks">
            {checks.length === 0 ? (
              <p role="status">
                <strong>No problems found.</strong> Every saved trace can be read, is complete and has a full check of its
                facts recorded with none wrong; every finding has its text and rests on records still in the case.
              </p>
            ) : (
              <p role="status">
                <strong>
                  The check points out {formatInt(checks.length)} thing{checks.length === 1 ? "" : "s"}.
                </strong>{" "}
                The report can be made as it is: each is said in the report where it applies, and nothing is left out because of it.
              </p>
            )}
            {byLevel(checks).map((g) => (
              <div key={g.level} className={`report-level report-level-${g.level}`}>
                <h4>
                  {LEVEL_NAMES[g.level]} <span className="muted small">({formatInt(g.checks.length)})</span>
                </h4>
                <ul>
                  {g.checks.map((c, i) => (
                    <li key={`${c.kind}-${i}`} data-check={c.kind}>
                      <About file={file} check={c} />
                      {/^[a-z]/.test(c.text) ? " " : ": "}
                      {c.text}
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        )}
        <div className="actions">
          <button type="button" className="btn subtle" onClick={() => setAgain((n) => n + 1)} disabled={data.loading}>
            Check again
          </button>
          <details className="small report-checked">
            <summary>What the check looks at</summary>
            <p className="muted">{CHECKED}</p>
          </details>
        </div>
      </div>

      <fieldset className="report-step report-parts">
        <legend>
          <h3>2. What goes in</h3>
        </legend>
        {REPORT_SECTIONS.map((s) => (
          <label key={s.id} className="report-part">
            <input type="checkbox" checked={picked.has(s.id)} onChange={(e) => toggle(s.id, e.target.checked)} />
            <span>{s.name}</span>
          </label>
        ))}
        {unprinted > 0 && (
          <p className="small report-notes-offer" role="status">
            You wrote {formatInt(unprinted)} note{unprinted === 1 ? "" : "s"} that the report would leave out.{" "}
            <button type="button" className="linklike small" onClick={() => toggleAll(OWN_NOTES)} data-include-notes>
              Include {unprinted === 1 ? "it" : "them"}
            </button>
          </p>
        )}
        <details className="fold report-parts-what">
          <summary>What each part holds</summary>
          <dl className="small">
            {REPORT_SECTIONS.map((s) => (
              <div key={s.id}>
                <dt>{s.name}</dt>
                <dd>{s.what}</dd>
              </div>
            ))}
          </dl>
        </details>
        {parkedShown() && (
          <label className="report-scene">
            <input
              type="checkbox"
              checked={scene}
              onChange={(e) => {
                setSceneInReports(e.target.checked);
                setScene(e.target.checked);
              }}
            />
            <span>
              {SCENE_CHOICE} <span className="muted small">({SCENE_CHOICE_WHY})</span>
            </span>
          </label>
        )}
        <p className="muted small report-kept">
          {ALWAYS_IN_REPORT}
          {left.length > 0 && (
            <>
              {" "}
              <strong>
                The report will say at its start that {left.length === 1 ? "this part was" : "these parts were"} left out:{" "}
                {left.map((s) => s.name).join("; ")}.
              </strong>
            </>
          )}
        </p>
      </fieldset>

      <fieldset className="report-step report-about">
        <legend>
          <h3>3. Details for page one</h3>
        </legend>
        <p className="muted small">
          Optional: who the report is for, a case reference, the victim's own address and what happened, printed on the report's
          first page. {aboutKeptText("case")}
        </p>
        <AboutFields value={about} onChange={setAbout} disabled={busy} />
      </fieldset>

      <div className="report-step">
        <h3>4. Save it</h3>
        <div className="actions">
          <button type="button" className="btn primary" disabled={busy || !data.data} onClick={() => void save("pdf")}>
            Save as PDF
          </button>
          <button
            type="button"
            className="btn"
            disabled={busy || !data.data}
            title="One file that opens in any browser, with the same content as the PDF. It loads nothing from the internet."
            onClick={() => void save("html")}
          >
            Save as HTML
          </button>
          <button
            type="button"
            className="btn"
            disabled={busy || !data.data}
            title="An Excel workbook: the report's answer and key figures on its first sheet, then the leads, transfers, small branches and labels of every saved trace as tables (amounts as exact text)"
            onClick={() => void save("xlsx")}
          >
            Save as Excel
          </button>
          {note && (
            <span className="small" role="status">
              {note}
            </span>
          )}
        </div>
        <p className="muted small" style={{ margin: 0 }}>
          The PDF and the HTML file say the same. The PDF has its page numbers and the "leads are not proof" line on every page;
          the HTML file is one page that can be searched, read aloud by a screen reader with its headings and tables, and prints
          with page breaks between traces. The Excel workbook has the answer and key figures on its first sheet and the traces'
          leads, transfers and labels as tables to sort and filter.
        </p>
        <ErrorBox error={error} />
      </div>
    </section>
  );
}
