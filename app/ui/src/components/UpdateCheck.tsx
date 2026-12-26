// Settings' "Version": which version runs, and a button that asks GitHub whether a newer one is
// published (before: the app could not tell that a security update exists). This request is made only
// on the press (`ct-service/src/update.rs`); the weekly look for new labels names the newest version
// too (ADR-0130), said here and on the start page. Nothing is installed.

import { useId, useState } from "react";
import { call } from "../api/client";
import type { LabelUpdateView, NewerVersionView, UpdateView } from "../api/types";
import { labelsComeApart, newerVersionText, versionLookText } from "../lib/labelUpdate";
import { externalHref } from "../lib/route";
import { CODE_DATE, ageText, updateText } from "../lib/updateCheck";
import { ErrorBox } from "./bits";

/** A newer version is out, as the last label file fetched says. */
export function NewerVersion({ newer }: { newer: NewerVersionView }) {
  return (
    <p className="small update-newer" data-newer-version>
      {newerVersionText(newer)}{" "}
      <a href={externalHref(newer.page)} target="_blank" rel="noreferrer">
        Open the releases page
      </a>
    </p>
  );
}

export function UpdateSection({ version, labels }: { version: string | null; labels: LabelUpdateView | null }) {
  const title = useId();
  const [busy, setBusy] = useState(false);
  const [found, setFound] = useState<UpdateView | null>(null);
  const [error, setError] = useState<unknown>(null);
  const check = async () => {
    setBusy(true);
    setError(null);
    try {
      setFound(await call("update_check", {}));
    } catch (e) {
      setFound(null);
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  const age = ageText(CODE_DATE, new Date(), labelsComeApart(labels));
  const newer = labels?.newer_version ?? null;
  return (
    <section className="panel" style={{ display: "grid", gap: 10 }} aria-labelledby={title} id="version">
      <h2 id={title}>Version</h2>
      <p className="small">
        {version ? (
          <>
            This is OpenChainTrail <strong>{version}</strong>.
          </>
        ) : (
          "OpenChainTrail"
        )}{" "}
        {versionLookText(labels)}
      </p>
      {/* The button's answer is the later one: it stands alone. */}
      {!found && (newer ? <NewerVersion newer={newer} /> : age && <p className="small update-newer">{age}</p>)}
      <div className="actions">
        <button type="button" className="btn" onClick={() => void check()} disabled={busy}>
          {busy ? "Asking…" : "Check for a newer version"}
        </button>
      </div>
      {found && (
        <p className={`small${found.newer ? " update-newer" : ""}`} role="status">
          {updateText(found)}{" "}
          {(found.newer || found.latest === null) && (
            <a href={externalHref(found.page)} target="_blank" rel="noreferrer">
              Open the releases page
            </a>
          )}
        </p>
      )}
      <ErrorBox error={error} />
      <details className="fold">
        <summary>What the check sends</summary>
        <p className="small" style={{ maxWidth: "75ch" }}>
          One request to api.github.com for the list of this project’s releases; the newest published one counts, also when the releases page marks it a
          pre-release. GitHub sees your internet address (or your proxy’s) and nothing about your lookups. Nothing is downloaded or installed: a newer
          version is fetched by you, from the releases page.
        </p>
      </details>
    </section>
  );
}
