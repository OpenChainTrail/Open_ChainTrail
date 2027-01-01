// The cases on this computer: open one, start one, or import one from a case file.

import { type FormEvent, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { call } from "../api/client";
import { ErrorBox, Loading, useLoad } from "../components/bits";
import { Announce } from "../components/Announce";
import { setCurrentCase, useCurrentCase } from "../lib/cases";
import { formatUtc, plural } from "../lib/format";
import { useAdvanced } from "../lib/level";
import { go, href } from "../lib/route";

/** Largest case file read for an import (bytes). */
const MAX_IMPORT = 256 * 1024 * 1024;

export function CasesView() {
  const [reloads, setReloads] = useState(0);
  const list = useLoad(() => call("case_list", {}), [reloads]);
  const current = useCurrentCase();
  const [title, setTitle] = useState("");
  const [createError, setCreateError] = useState<unknown>(null);
  const [starting, setStarting] = useState(false);
  const name = useRef<HTMLInputElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const advanced = useAdvanced();
  const start = () => {
    flushSync(() => setStarting(true));
    name.current?.focus();
  };
  const [importNote, setImportNote] = useState("");
  const [importError, setImportError] = useState<unknown>(null);

  const create = async (e: FormEvent) => {
    e.preventDefault();
    setCreateError(null);
    try {
      const c = await call("case_create", { title });
      setCurrentCase({ id: c.id, title: c.title });
      go({ page: "case", id: c.id });
    } catch (err) {
      setCreateError(err);
    }
  };

  const importFile = async (file: File | undefined) => {
    if (!file) return;
    setImportError(null);
    setImportNote("");
    if (file.size > MAX_IMPORT) {
      setImportError(new Error("That file is too large to be an OpenChainTrail case file."));
      return;
    }
    setImportNote(`Reading ${file.name}…`);
    try {
      // Sent as the file's text: the service reads it into its own records, so a large file is
      // never held as a tree of JSON values on the way (ADR-0090).
      const c = await call("case_import", { bundle: await file.text() });
      setImportNote("");
      setCurrentCase({ id: c.id, title: c.title });
      go({ page: "case", id: c.id });
    } catch (err) {
      setImportNote("");
      setImportError(err);
    }
  };

  const sure = list.data;
  return (
    <div className="page">
      <div className="page-inner cases">
        <header className="page-start with-acts">
          <h1>Your cases</h1>
          <div className="actions">
            <button type="button" className="btn" onClick={() => picker.current?.click()}>
              Import a case file
            </button>
            <button type="button" className="btn primary" aria-expanded={starting} onClick={start}>
              Start a case
            </button>
          </div>
          <input
            ref={picker}
            type="file"
            hidden
            aria-label="Case file (.json)"
            accept=".json,application/json"
            onChange={(e) => {
              void importFile(e.target.files?.[0]);
              e.target.value = "";
            }}
          />
        </header>

        {starting && (
          <form onSubmit={create} className="panel case-start" aria-label="Start a case">
            <label className="field">
              <span>Name of the case</span>
              <input ref={name} value={title} onChange={(e) => setTitle(e.target.value)} placeholder="e.g. Exchange hack, March 2026" maxLength={200} required />
            </label>
            <button className="btn primary" type="submit">
              Start case
            </button>
            <ErrorBox error={createError} />
          </form>
        )}
        {importNote && <p className="small">{importNote}</p>}
        <Announce text={importNote} />
        <ErrorBox error={importError} />

        {list.loading && <Loading what="Loading cases…" />}
        <ErrorBox error={list.error} />
        {sure && sure.cases.length === 0 && (
          <p className="muted">No cases yet. Start one here, or save a trace into a new case from its results.</p>
        )}
        {sure && sure.cases.length > 0 && (
          <ul className="case-list">
            {sure.cases.map((c) => (
              <li key={c.id}>
                <div>
                  <h2>
                    <a href={href({ page: "case", id: c.id })}>{c.title}</a>
                  </h2>
                  {current?.id === c.id && <p className="muted">You are working in this case</p>}
                </div>
                <span>{c.traces === 0 ? "No traces" : plural(c.traces, "trace")}</span>
                <span title="Notes on addresses and transactions">{c.annotations === 0 ? "No notes" : plural(c.annotations, "note")}</span>
                <span className="muted" title={`Changed ${formatUtc(c.updated_at)}, started ${formatUtc(c.created_at)}`}>
                  Changed {formatUtc(c.updated_at).slice(0, 10)}
                </span>
              </li>
            ))}
          </ul>
        )}
        {sure && sure.problems.length > 0 && (
          <div className="error" role="alert">
            {sure.problems.map((p) => (
              <p key={p} style={{ margin: 0 }}>
                {p}
              </p>
            ))}
          </div>
        )}
        {sure && (
          <p className="muted">
            Cases are kept on this computer only{advanced && <>, in {sure.folder}</>}.{" "}
            <button type="button" className="linklike" onClick={() => setReloads((n) => n + 1)}>
              Refresh
            </button>
          </p>
        )}
      </div>
    </div>
  );
}
