// Saving the evidence bundle (ADR-0060): gathers the report, the result, the facts the trace
// read and the request lists, and saves them as one ZIP with a checksum of each file. Loaded
// only when a bundle is made (it brings the PDF writer).

import { statusVersion } from "./madeWith";
import { asServiceError, call } from "../api/client";
import type { CalendarAnswerView, Verification, VerifyRequest } from "../api/types";
import { type BundleAnswers, type BundleParts, bundleAnswers, bundleFiles, groupedFingerprint, timestampFiles } from "./bundle";
import { logReport } from "./caseReportData";
import { isDemo } from "./demo";
import { importedBundleText } from "./imported";
import { download, exportBaseName, jsonExportText, leadsCsvWithProvenance, provenance, status } from "./export";
import type { AnyTrace } from "./graph";
import { toTrace } from "./model";
import { commitment, bytesHex, hexBytes } from "./ots";
import { traceReportPdf } from "./pdfExport";
import { traceReportHtml } from "./htmlExport";
import { mainRouteTxids } from "./reportParts";
import type { TraceContext } from "./report";
import { zipStored } from "./xlsx";
import { fetchedPacksText } from "./labelUpdate";

/**
 * Saves the evidence bundle of one trace and says where it went and what its fingerprint is.
 * `target`: where the facts the trace read are kept (this run's record, or the saved trace);
 * `log`: the case and saved trace, to note the bundle and its fingerprint in the case's
 * activity. `verification`: the facts check run on this trace in this session, if any.
 * `choices` (ADR-0072, both off unless the user ticks them): `answers` adds the answers as
 * received for the main route's transactions; `timestamp` sends one hash to the OpenTimestamps
 * calendars and adds the proof.
 */
export async function exportBundle(
  view: AnyTrace,
  ctx: TraceContext,
  verification: Verification | null,
  target: VerifyRequest | null,
  log?: { case: string; trace: string },
  choices: { answers?: boolean; timestamp?: boolean } = {},
): Promise<string> {
  const t = toTrace(view);
  const made = new Date();
  const s = await status();
  const meta = provenance(t, s, made, isDemo(), ctx.imported);
  // No record kept (or it cannot be read): the bundle is made without it and says so.
  const facts = target ? await call("trace_evidence", target).then((e) => e.text, () => null) : null;
  const traceRequests = t.source.view.data?.requests ?? null;
  let answers: BundleAnswers | null = null;
  if (choices.answers) {
    const txs = mainRouteTxids(t);
    const evidence = t.source.view.data?.evidence ?? "";
    const got = evidence
      ? await call("trace_answers", { evidence, txs }).catch(() => null)
      : null;
    answers = bundleAnswers(got ?? { held: false, answers: [], not_kept: 0, withheld: 0 }, txs, traceRequests);
  }
  const parts: BundleParts = {
    app: `OpenChainTrail${s ? ` ${statusVersion(s)}` : meta.app_version ? ` ${meta.app_version}` : ""}`,
    subject: meta.settings,
    demo: isDemo(),
    imported: ctx.imported ? importedBundleText(ctx.imported) : undefined,
    made,
    pdf: await traceReportPdf(view, { ...ctx, verification: verification ?? undefined }, log),
    html: await traceReportHtml(view, { ...ctx, verification: verification ?? undefined }, log),
    json: jsonExportText(t, verification, s, made, ctx.imported),
    labelFile: t.source.view.data ? fetchedPacksText(t.source.view.data.labels) : null,
    leads: leadsCsvWithProvenance(t, meta),
    facts,
    traceRequests,
    check: verification ? { at: verification.verified_at, requests: verification.requests ?? null } : null,
    answers,
    timestamp: !!choices.timestamp,
    // The pictures the report prints, each file as taken (ADR-0075).
    pictures: [...(ctx.pictures ?? []), ...(ctx.followed ?? []).flatMap((f) => f.pictures ?? [])].flatMap((p) => (p.original ? [{ p, bytes: p.original }] : [])),
  };
  const { files, fingerprint } = bundleFiles(parts);
  // The timestamp is made from the fingerprint, so after the checksums and outside them: one
  // hash of the fingerprint with 16 random bytes goes out, never the fingerprint (ADR-0072).
  let stamped = "";
  if (choices.timestamp) {
    const nonce = crypto.getRandomValues(new Uint8Array(16));
    const asked = new Date();
    const digest = bytesHex(commitment(hexBytes(fingerprint), nonce));
    let calendars: CalendarAnswerView[] | null = null;
    let failure: string | null = null;
    try {
      calendars = (await call("timestamp_digest", { digest })).calendars;
    } catch (e) {
      failure = asServiceError(e).message;
    }
    const ts = timestampFiles(fingerprint, nonce, calendars, asked, failure);
    files.push(...ts.files);
    stamped = ts.summary;
  }
  const name = `${exportBaseName(t)}-evidence-${fingerprint.slice(0, 16)}.zip`;
  const result = await download(name, zipStored(files), "application/zip");
  const included = [answers?.answers.length ? `${answers.answers.length} answers as received` : "", stamped ? stamped.replace(/\.$/, "") : ""].filter(Boolean);
  await logReport(
    log?.case,
    `Evidence bundle of saved trace ${log?.trace ?? ""} made, fingerprint ${fingerprint}${included.length ? `; ${included.join("; ")}` : ""}`,
    result,
  );
  if (result.startsWith("Not saved")) return result;
  const extra = [
    answers ? (answers.answers.length > 0 ? `With ${answers.answers.length} answer${answers.answers.length === 1 ? "" : "s"} as received.` : "No answers as received could be included: the README says why.") : "",
    stamped,
  ].filter(Boolean);
  return `${result} Bundle fingerprint: ${groupedFingerprint(fingerprint)}. Note it somewhere else: it shows later that the files were not changed, never that the trace is right.${extra.length ? ` ${extra.join(" ")}` : ""}`;
}
