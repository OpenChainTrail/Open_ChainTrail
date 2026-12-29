// Every file the board saves, for its Export menu (ExportMenu.tsx) and "Report to hand over"
// beside "Save to case" (handover.tsx, the short report): the reports with what they print beside the trace (the case's notes,
// the check of the facts, the details for page one, the pictures), the data, the evidence
// bundle with its two choices, and the graph as a picture; where the last one went, said once
// for screen readers; and the menu closing on a click anywhere else, as a menu does.

import { type RefObject, useEffect, useId, useRef, useState, useSyncExternalStore } from "react";
import { call } from "../../api/client";
import type { CaseAbout, Verification, VerifyRequest } from "../../api/types";
import { caseDrafts } from "../../lib/drafts";
import { exportCsv, exportJson, exportPng } from "../../lib/export";
import type { FactCheck } from "../../lib/factCheck";
import { freezeHeld, freezeReadingFor } from "../../lib/freezeRead";
import type { Display } from "../../lib/graph";
import type { Trace } from "../../lib/model";
import type { PictureSource } from "../../lib/pictureSource";
import { lookFound } from "../../lib/autoLook";
import { aboutGiven, aboutPayment, aboutSkipped, aboutStart, aboutTrimmed, carriedOver, carryAbout, handoverAbout, savedAbout, savedAboutStart, rememberPerson, savedCopies, sessionAbout, setSessionAbout, watchSavedCopies } from "../../lib/reportAbout";
import type { FollowedPart, TraceContext } from "../../lib/report";
import { reportNotesCount } from "../../lib/reportNotes";
import { boardPictures } from "../../lib/reportPictures";
import { traceKey } from "../../lib/snips";
import { sceneInReports, setSceneInReports } from "../../lib/scenePref";
import { type CaseCtx, caseChanged, useCaseFile } from "../CaseNotes";
import type { GraphControls } from "../GraphCanvas";
import { pastService, startsAtMatch } from "../NextSteps";

export function useExports(o: {
  trace: Trace;
  /** For the reports: the saved trace's case title, note and when it was saved. */
  report?: TraceContext;
  caseCtx: CaseCtx | null;
  savedTrace: string | null;
  check: FactCheck;
  verifyTarget?: VerifyRequest | null;
  pictures: PictureSource;
  /** The traces followed on from its points (ADR-0074). */
  followed: FollowedPart[];
  said: (text: string) => void;
  /** The graph as drawn, for its picture. */
  graph: { controls: RefObject<GraphControls | null>; display: Display; hideBp: number };
}) {
  const { trace, report, caseCtx, savedTrace, check, verifyTarget, pictures, followed, said, graph } = o;
  const { verification, target } = check;
  /** Where the last export went ("Saved to …"). */
  const [saved, setSaved] = useState("");
  const ref = useRef<HTMLDetailsElement>(null);
  const id = useId();
  // The details for a report's first page (ADR-0068): the saved trace's, with its case's name and
  // reference; otherwise this window's, kept until ChainTrail closes.
  // This window's are the trace's own: another trace's report never prints them.
  const aboutKey = traceKey(trace);
  // Saved to a case from this very page, its reports are that case's: they print its title, name
  // and reference as the saved trace's own page does.
  const copies = useSyncExternalStore(watchSavedCopies, () => savedCopies(aboutKey));
  const copy = savedTrace ? undefined : copies[copies.length - 1];
  const copyFile = useCaseFile(copy?.id).file;
  const savedHere = copy && copyFile?.traces.some((t) => t.id === copy.trace) ? { file: copyFile, trace: copy.trace } : null;
  const aboutCase = savedTrace && caseCtx ? { file: caseCtx.file, trace: savedTrace } : savedHere;
  const caseTitle = report?.caseTitle ?? savedHere?.file.title;
  /** The case whose notes a report may print: the one it is saved in, else the one being worked in. */
  const notesFile = savedHere?.file ?? caseCtx?.file;
  const traceNote = report?.traceNote ?? savedHere?.file.traces.find((t) => t.id === savedHere.trace)?.note;
  const [, aboutKept] = useState(0);
  const about: CaseAbout | null = aboutCase ? savedAbout(aboutCase.file, aboutCase.trace) : sessionAbout(aboutKey);
  // What a report prints is read when it is made: details kept a moment ago (the handover report
  // asks for them and is made at once) are in it before the next render.
  const aboutNow = useRef(about);
  useEffect(() => {
    aboutNow.current = about;
  }, [about]);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [picturesOpen, setPicturesOpen] = useState(false);
  /** The report's pictures, read when a report is made. */
  const reportPictures = () => boardPictures(pictures, followed);
  const [scene, setScene] = useState(sceneInReports);
  // The evidence bundle's two choices (ADR-0072): off each time, never remembered.
  const [withAnswers, setWithAnswers] = useState(false);
  const [withStamp, setWithStamp] = useState(false);
  // Notes are written for oneself: like a case report, a trace's report prints them only when ticked.
  const [withNotes, setWithNotes] = useState(false);
  const notes = withNotes
    ? { caseNotes: caseTitle ? notesFile?.notes : undefined, annotations: notesFile?.annotations ?? [], traceNote }
    : { caseNotes: undefined, annotations: [], traceNote: undefined };
  const notesCount = reportNotesCount(trace, {
    caseTitle,
    caseNotes: notesFile?.notes,
    traceNote,
    annotations: notesFile?.annotations,
  });
  const keepAbout = async (a: CaseAbout) => {
    aboutGiven(aboutKey);
    if (aboutCase) {
      caseChanged(await call("case_update_trace", { id: aboutCase.file.id, trace: aboutCase.trace, about: a }));
      aboutNow.current = aboutTrimmed(a);
      rememberPerson(a);
    } else {
      setSessionAbout(aboutKey, a);
      aboutKept((n) => n + 1);
      aboutNow.current = sessionAbout(aboutKey);
      // The trace was saved to a case from this window before the details were typed: they go
      // into that case too, unless it has its own (ADR-0068).
      for (const file of await carryAbout(a, { get: (id) => call("case_get", { id }), update: (id, trace, about) => call("case_update_trace", { id, trace, about }) }, savedCopies(aboutKey))) caseChanged(file);
    }
  };
  // The Export menu closes on a click anywhere else, as a menu does.
  useEffect(() => {
    const close = (e: PointerEvent) => {
      const menu = ref.current;
      if (menu?.open && !menu.contains(e.target as Node)) menu.removeAttribute("open");
    };
    document.addEventListener("pointerdown", close);
    return () => document.removeEventListener("pointerdown", close);
  }, []);
  const exporting = (p: Promise<string> | null) => {
    if (!p) {
      setSaved("There is no graph to save at the current setting.");
      said("There is no graph to save at the current setting.");
      return;
    }
    setSaved("Saving…");
    const done = (text: string) => {
      setSaved(text);
      said(text);
    };
    p.then(done, (e: unknown) => done(`Not saved: ${e instanceof Error ? e.message : String(e)}`));
  };
  /** What a report prints beside the trace: the case's notes, the check, page one, the pictures. */
  const reportContextWith = async (checked: Verification | null): Promise<TraceContext> => ({
    ...report,
    caseTitle,
    past: report?.past ?? pastService(trace),
    matched: report?.matched ?? startsAtMatch(),
    look: lookFound(trace.source.view),
    ...notes,
    verification: checked ?? undefined,
    about: aboutNow.current,
    // The balance and freeze state the screen read (ADR-0084): the report waits a short while
    // for a read not in yet, and says so plainly when it did not come.
    // Of an imported trace nobody asked about, only what was read when they pressed for it.
    freeze: report?.imported === "not_checked" ? freezeHeld(trace) : await freezeReadingFor(trace),
    ...(await reportPictures()),
  });
  const reportContext = () => reportContextWith(verification);
  /** A saved trace's case and its id there, for the case's activity log. */
  const logIn = () => (verifyTarget?.case && verifyTarget.trace ? { case: verifyTarget.case, trace: verifyTarget.trace } : undefined);
  return {
    ref,
    id,
    saved,
    about,
    /** What the form for them opens with: the case's, the trace's own, or the name and reference
     * last given in this window. */
    aboutStart: aboutCase ? savedAboutStart(aboutCase.file, aboutCase.trace) : aboutStart(aboutKey),
    /** The name and reference in it are the last report's, not given for this trace yet. */
    aboutCarried: carriedOver(aboutCase ? savedAboutStart(aboutCase.file, aboutCase.trace) : aboutStart(aboutKey), about),
    /** Whether they still have to be asked for: in a case, the case's name alone does not say what
     * happened with this payment. */
    aboutMissing: aboutCase !== null && !aboutPayment(about),
    /** The details for page one are kept in a case. */
    inCase: !!aboutCase,
    /** Saved to a case from this window: they are kept there too. */
    savedCopy: copies.length > 0,
    /** Where the form keeps what is typed until it is saved. */
    aboutDraft: aboutCase ? `${caseDrafts(aboutCase.file.id)}about:${aboutCase.trace}` : `about:${aboutKey}`,
    keepAbout,
    /** "Skip": the handover report leaves them out. By the trace, as `shortPdfWith` asks. */
    skipAbout: () => aboutSkipped(aboutKey),
    aboutOpen,
    setAboutOpen,
    picturesOpen,
    setPicturesOpen,
    scene,
    /** "Put the 3D picture in reports", remembered for the next report. */
    chooseScene: (on: boolean) => {
      setSceneInReports(on);
      setScene(on);
    },
    withAnswers,
    setWithAnswers,
    withStamp,
    setWithStamp,
    /** How many notes of the person's the case, this trace and its addresses carry. */
    notesCount,
    withNotes,
    setWithNotes,
    /** The full report as a PDF: in the Export menu, and beside "Save to case" at the top of the results. */
    savePdf: () =>
      exporting(
        (async () => {
          const { exportTracePdf } = await import("../../lib/pdfExport");
          return exportTracePdf(trace, await reportContext(), logIn());
        })(),
      ),
    /** The short report with this check's result, or none (not checked): "Report to hand
     * over" (ADR-0089), which may save it after its page was left, so it says where it went
     * itself. Built from what the board holds when it is asked. */
    shortPdfWith: async (checked: Verification | null): Promise<string> => {
      const { exportShortPdf } = await import("../../lib/pdfExport");
      const ctx = await reportContextWith(checked);
      return exportShortPdf(trace, { ...ctx, about: handoverAbout(aboutKey, ctx.about ?? null) }, logIn());
    },
    saveHtml: () =>
      exporting(
        (async () => {
          const { exportTraceHtml } = await import("../../lib/htmlExport");
          return exportTraceHtml(trace, await reportContext(), logIn());
        })(),
      ),
    saveXlsx: () =>
      exporting(
        (async () => {
          const { exportTraceXlsx } = await import("../../lib/xlsxExport");
          return exportTraceXlsx(trace, await reportContext(), logIn());
        })(),
      ),
    saveJson: () => exporting(exportJson(trace, verification, report?.imported)),
    saveCsv: () => exporting(exportCsv(trace, report?.imported)),
    saveBundle: () =>
      exporting(
        (async () => {
          const { exportBundle } = await import("../../lib/bundleExport");
          return exportBundle(
            trace,
            {
              ...report,
              past: report?.past ?? pastService(trace),
              matched: report?.matched ?? startsAtMatch(),
              look: lookFound(trace.source.view),
              ...notes,
              about,
              // The bundle is the trace's own (ADR-0074): its pictures, without the followed traces.
              pictures: (await reportPictures()).pictures,
            },
            verification,
            target,
            logIn(),
            { answers: withAnswers, timestamp: withStamp },
          );
        })(),
      ),
    savePng: () => {
      const png = graph.controls.current?.png() ?? "";
      exporting(exportPng(trace, png, pngNote(trace, graph.display, graph.hideBp, followed.length), report?.imported));
    },
  };
}

export type Exports = ReturnType<typeof useExports>;

/** What the graph's picture says under it: what it draws of the trace, and how to read its lines. */
function pngNote(trace: Trace, display: Display, hideBp: number, followed: number): string {
  const account = trace.chain !== "bitcoin";
  const linesNote = account
    ? `Amounts on lines are in the asset of the point they leave (lines out of a swap say their asset); line widths use the share of the traced ${trace.seedAsset.symbol} they stand for.`
    : "Amounts on lines are BTC.";
  return `Drawn: ${display.mainOnly ? "the main route and what is beside it, " : ""}${display.shown} of ${display.total} ${account ? "points (addresses, one per asset, and swaps)" : "addresses"}${display.hidden > 0 ? `; ${display.hidden} with flows under ${(hideBp / 100).toFixed(hideBp % 100 ? 1 : 0)}% of the traced amount hidden` : ""}${display.groups.size > 0 ? display.mainOnly ? "; the other routes gathered in groups" : "; smaller branches grouped and runs of addresses collapsed" : ""}. ${linesNote}${followed > 0 ? ` Dotted lines and points with a number by the name: ${followed === 1 ? "a trace" : `${followed} traces`} you followed on from its points, each its own result (in the PDF report, not in the CSV and JSON exports).` : ""} Every lead is in the CSV and JSON exports.`;
}
