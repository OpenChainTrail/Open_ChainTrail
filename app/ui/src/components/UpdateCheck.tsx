// Settings' "Version": which version runs, and a button that asks GitHub whether a newer one is
// published (before: the app could not tell that a security update exists). Asked only on the
// press, never at start or on a timer; nothing is downloaded or installed (`ct-service/src/update.rs`).

import { useId, useState } from "react";
import { call } from "../api/client";
import type { UpdateView } from "../api/types";
import { CODE_DATE, ageText, updateText } from "../lib/updateCheck";
import { ErrorBox } from "./bits";

export function UpdateSection({ version }: { version: string | null }) {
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
  const age = ageText(CODE_DATE, new Date());
  return (
    <section className="panel" style={{ display: "grid", gap: 10 }} aria-labelledby={title} id="version">
      <h2 id={title}>Version</h2>
      <p className="small">
        {version ? (
          <>
            This is ChainTrail <strong>{version}</strong>.
          </>
        ) : (
          "ChainTrail"
        )}{" "}
        It never looks for updates on its own.
      </p>
      {age && <p className="small update-newer">{age}</p>}
      <div className="actions">
        <button type="button" className="btn" onClick={() => void check()} disabled={busy}>
          {busy ? "Asking…" : "Check for a newer version"}
        </button>
      </div>
      {found && (
        <p className={`small${found.newer ? " update-newer" : ""}`} role="status">
          {updateText(found)}{" "}
          {(found.newer || found.latest === null) && (
            <a href={found.page} target="_blank" rel="noreferrer">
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
