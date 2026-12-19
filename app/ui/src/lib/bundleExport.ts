// Saving the evidence bundle (ADR-0060): gathers the report, the result, the facts the trace
// read and the request lists, and saves them as one ZIP with a checksum of each file. Loaded
// only when a bundle is made (it brings the PDF writer).

import { call } from "../api/client";
import type { Verification, VerifyRequest } from "../api/types";
import { type BundleParts, bundleFiles, groupedFingerprint } from "./bundle";
import { logReport } from "./caseReportData";
import { download, exportBaseName, jsonExportText, leadsCsvWithProvenance, provenance, status } from "./export";
import type { AnyTrace } from "./graph";
import { toTrace } from "./model";
import { traceReportPdf } from "./pdfExport";
import type { TraceContext } from "./report";
import { zipStored } from "./xlsx";

/**
 * Saves the evidence bundle of one trace and says where it went and what its fingerprint is.
 * `target`: where the facts the trace read are kept (this run's record, or the saved trace);
 * `log`: the case and saved trace, to note the bundle and its fingerprint in the case's
 * activity. `verification`: the facts check run on this trace in this session, if any.
 */
export async function exportBundle(
  view: AnyTrace,
  ctx: TraceContext,
  verification: Verification | null,
  target: VerifyRequest | null,
  log?: { case: string; trace: string },
): Promise<string> {
  const t = toTrace(view);
  const made = new Date();
  const s = await status();
  const meta = provenance(t, s, made);
  // No record kept (or it cannot be read): the bundle is made without it and says so.
  const facts = target ? await call("trace_evidence", target).then((e) => e.text, () => null) : null;
  const parts: BundleParts = {
    app: `ChainTrail${meta.app_version ? ` ${meta.app_version}` : ""}`,
    subject: meta.settings,
    made,
    pdf: await traceReportPdf(view, { ...ctx, verification: verification ?? undefined }, log),
    json: jsonExportText(t, verification, s, made),
    leads: leadsCsvWithProvenance(t, meta),
    facts,
    traceRequests: t.source.view.data?.requests ?? null,
    check: verification ? { at: verification.verified_at, requests: verification.requests ?? null } : null,
  };
  const { files, fingerprint } = bundleFiles(parts);
  const name = `${exportBaseName(t)}-evidence-${fingerprint.slice(0, 16)}.zip`;
  const result = await download(name, zipStored(files), "application/zip");
  await logReport(log?.case, `Evidence bundle of saved trace ${log?.trace ?? ""} made, fingerprint ${fingerprint}`, result);
  if (result.startsWith("Not saved")) return result;
  return `${result} Bundle fingerprint: ${groupedFingerprint(fingerprint)}. Note it somewhere else: it shows later that the files were not changed, never that the trace is right.`;
}
