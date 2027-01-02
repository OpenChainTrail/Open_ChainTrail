import { type FormEvent, useState } from "react";
import { call } from "../api/client";
import type { ForgetView, SettingsView } from "../api/types";
import { setCurrentCase } from "../lib/cases";
import { dropDrafts } from "../lib/drafts";
import { forgetOpenedTraces } from "../lib/openedTraces";
import { tasks } from "../lib/tasks";
import { ADDRESS_LABELS } from "../lib/labelUpdate";
import { clearRecent } from "../lib/recent";
import { readWatched } from "../lib/watch";
import { href } from "../lib/route";
import { AREA_NAMES, type PrivacyArea, privacyAnchor, rowsFor } from "../lib/privacy";
import { ErrorBox } from "./bits";

const AREAS: PrivacyArea[] = ["bitcoin", "ethereum", "rollups", "tron", "labels", "app"];

/** How many services an area's table names. */
function hostCount(area: PrivacyArea): string {
  const n = new Set(rowsFor(area).flatMap((r) => r.hosts.map((h) => h.host))).size;
  return n === 1 ? "1 service" : `${n} services`;
}

/** Who sees your lookups: every host ChainTrail asks, per chain and action (`lib/privacy.ts`).
 * `weekly`: this copy fetches new address labels by itself (ADR-0130). */
export function WhoSees({ weekly = false }: { weekly?: boolean }) {
  return (
    <section aria-labelledby="who-sees">
      <details className="set-row">
        <summary>
          <h3 id="who-sees">Who sees your lookups</h3>
          <span className="muted">Public data services see the address and your internet address.</span>
          <span className="set-act set-link">See the list</span>
        </summary>
        <div className="set-body">
      <p className="small" style={{ maxWidth: "75ch" }}>
        OpenChainTrail has no server of its own and sends no usage data anywhere. To read a chain it asks the public
        services below. Each one sees the addresses and transactions it is asked about and your internet address (or
        your proxy's, below), and never your cases, notes, findings or labels.
      </p>
      {weekly && (
        <p className="small" style={{ maxWidth: "75ch" }}>
          Once a week OpenChainTrail also fetches new address labels from GitHub, by itself; nothing about you or your lookups is
          sent. <a href={href({ page: "settings", section: ADDRESS_LABELS })}>Switch it off under Address labels</a>
        </p>
      )}
      <details className="fold">
        <summary>With your own API key, and the lookups that start by themselves</summary>
        <div className="small" style={{ maxWidth: "75ch", display: "grid", gap: 8 }}>
          <p>
            A service asked with your own free API key can also tie those requests to your account, and shows them in its
            dashboard.
          </p>
          <p>Three short lookups start by themselves:</p>
          <ul>
            <li>
              When a trace ends at a deposit address that a service empties and no label names, OpenChainTrail reads one step
              further, from the services the trace itself asks. It is listed with the running work, where you can stop it.
            </li>
            <li>
              When a forward trace of a token its issuer can freeze is on screen, also a saved one opened again, it reads the address the payment went to once: what it holds now and whether it is frozen (not for a trace from an imported case file, until you ask or its facts are checked here). This also
              asks the freeze list's second source, listed below under an address page's freeze list.
            </li>
            <li>
              The wallets you watch are looked up every 15 minutes while OpenChainTrail is open, at the services listed below for their chain, until you stop
              watching them.
            </li>
          </ul>
        </div>
      </details>
      {AREAS.map((area) => (
        // One line each until opened; a link to a part opens it (views/SettingsView.tsx).
        <details key={area} id={privacyAnchor(area)} className="fold">
          <summary>
            <h4>{AREA_NAMES[area]}</h4> <span className="muted small">{hostCount(area)}</span>
          </summary>
          <table className="ledger">
            <thead>
              <tr>
                <th scope="col">When</th>
                <th scope="col">Host</th>
                <th scope="col">Asked for</th>
              </tr>
            </thead>
            <tbody>
              {rowsFor(area).flatMap((row) =>
                row.hosts.map((h, i) => (
                  <tr key={`${row.action}-${h.host}`}>
                    <td>{i === 0 ? row.action : ""}</td>
                    <td className="mono host">{h.host}</td>
                    <td>
                      {h.what}
                      {h.key === "required" && " (with your API key)"}
                      {h.key === "optional" && " (with your API key, if you saved one)"}
                    </td>
                  </tr>
                )),
              )}
            </tbody>
          </table>
        </details>
      ))}
      <p className="muted small" style={{ maxWidth: "75ch" }}>
        Other links you open yourself (documentation, a provider's sign-up page) go to those sites in your browser.
        Case files, the cache and the log stay in your OpenChainTrail data folder on this computer; full-disk encryption
        (FileVault, BitLocker, LUKS) protects them if the computer is lost. The same list is in PRIVACY.md.
      </p>
        </div>
      </details>
    </section>
  );
}

/** The proxy every request goes through: saved now, used from the next start; a proxy set or
 * changed stops this run's lookups until then (none goes around it). */
export function ProxySection({ settings, onSaved }: { settings: SettingsView | null; onSaved: (s: SettingsView) => void }) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const send = async (value: string) => {
    setError(null);
    setBusy(true);
    try {
      onSaved(await call("settings_set_proxy", { proxy: value }));
      setText("");
    } catch (err) {
      setError(err);
    } finally {
      setBusy(false);
    }
  };
  const save = (e: FormEvent) => {
    e.preventDefault();
    void send(text.trim());
  };
  const saved = settings?.proxy ?? null;
  const inUse = settings?.proxy_in_use ?? null;
  const stopped = Boolean(settings?.proxy_pending || settings?.proxy_unusable);
  const [open, setOpen] = useState(false);
  return (
    <section aria-labelledby="proxy">
      <details className="set-row" open={open || stopped} onToggle={(e) => setOpen(e.currentTarget.open)}>
        <summary>
          <h3 id="proxy">Proxy</h3>
          <span className={stopped ? "caution-text" : "muted"}>
            {stopped ? "Nothing is sent for now." : inUse ? "In use." : saved ? "Saved for the next start." : "None set here."} Hides your internet address, not what you
            look up.
          </span>
          <span className="set-act set-link">{saved ? "Change" : "Set a proxy"}</span>
        </summary>
        <div className="set-body">
      <p className="small" style={{ maxWidth: "75ch" }}>
        Send every request through a proxy, so the services above see the proxy's internet address instead of yours.
        HTTP, HTTPS and SOCKS5 proxies work; for Tor, use <span className="mono">socks5h://127.0.0.1:9050</span>. The proxy
        looks up host names too, also when you type <span className="mono">socks5://</span>. A proxy hides your address, not
        what you look up.
      </p>
      {settings && (
        <p className="small" role="status">
          {settings.proxy_pending ? (
            <strong data-proxy-pending>
              Nothing is sent until OpenChainTrail starts again: the proxy you saved applies from the next start, and no lookup goes out around
              it meanwhile. Close OpenChainTrail and open it again to go on.
            </strong>
          ) : settings.proxy_unusable ? (
            // Never "connects directly": a proxy that cannot be used stops every request.
            <>Nothing is sent: the proxy in Settings cannot be used.</>
          ) : inUse ? (
            <>
              This run sends its requests through <strong className="mono">{inUse}</strong>.
            </>
          ) : (
            <>OpenChainTrail uses no proxy of its own: this run connects the way this computer does, directly or through a proxy set for the whole system.</>
          )}{" "}
          {saved !== inUse &&
            (saved ? (
              <>
                <strong className="mono">{saved}</strong> is saved and applies when OpenChainTrail starts again.
              </>
            ) : (
              <>The proxy was removed: direct connections apply when OpenChainTrail starts again.</>
            ))}
        </p>
      )}
      <form onSubmit={save} style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "end" }}>
        <label className="field" style={{ flex: "1 1 22rem" }}>
          <span>{saved ? "Replace the proxy" : "Proxy address"}</span>
          <input
            className="mono"
            autoComplete="off"
            spellCheck={false}
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder="socks5h://127.0.0.1:9050"
          />
        </label>
        <button className="btn primary" type="submit" disabled={busy || text.trim().length === 0}>
          Save
        </button>
        {saved && (
          <button className="btn" type="button" onClick={() => void send("")} disabled={busy}>
            Remove proxy
          </button>
        )}
      </form>
      <ErrorBox error={error} />
      <p className="muted small" style={{ maxWidth: "75ch" }}>
        Kept as plain text in the settings file on this computer, a password in it too. It is never shown again.
      </p>
        </div>
      </details>
    </section>
  );
}

/** Forget my data: the cache, the log, the recent list and the traces this window keeps open; case files and the user's own labels are kept. */
export function ForgetSection() {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<ForgetView | null>(null);
  const [error, setError] = useState<unknown>(null);
  const forget = async () => {
    setError(null);
    setBusy(true);
    try {
      // What runs is stopped and not kept: it would write what it reads back after this.
      tasks.forget();
      const v = await call("data_forget", {});
      clearRecent();
      dropDrafts();
      forgetOpenedTraces();
      void readWatched();
      // The case being worked in is remembered by its title in this window: that goes too.
      setCurrentCase(null);
      setDone(v);
      setAsking(false);
    } catch (err) {
      setError(err);
    } finally {
      setBusy(false);
    }
  };
  return (
    <section aria-labelledby="forget" className="set-row">
      <div className="set-head">
        <h3 id="forget">Forget my data</h3>
        <span className="muted">Clears lookups and finished traces. Keeps your keys, cases and own labels.</span>
        {!asking && (
          <button className="linklike danger set-act" type="button" aria-label="Forget my data…" onClick={() => (setDone(null), setAsking(true))}>
            Forget
          </button>
        )}
      </div>
      <div className="set-body">
      <details className="fold">
        <summary>Everything it clears and keeps</summary>
        <p className="small" style={{ maxWidth: "75ch" }}>
        Deletes what OpenChainTrail keeps on its own: the cache of everything read from the chains, the log file, the
        last finished traces it keeps to show again, a damaged settings file it set aside, the list of recent lookups, the wallets you watch, text you typed and did not save, and which case you were working in. A trace or check still running is stopped and not kept. In a web browser, the pages you
        opened stay in the browser's own history: clear that there, or use a private window. Your API keys, the proxy, your case files and your own labels are kept,
        and so are the address labels fetched from this project, which say nothing about you.
        </p>
      </details>
      {asking && (
        <div role="group" aria-label="Confirm forgetting" style={{ display: "grid", gap: 8 }}>
          <p className="small">
            <strong>Delete the cache, the log and the recent list now?</strong> This cannot be undone; later lookups read
            the chains again.
          </p>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn primary" type="button" onClick={() => void forget()} disabled={busy}>
              {busy ? "Forgetting…" : "Delete them"}
            </button>
            <button className="btn" type="button" onClick={() => setAsking(false)} disabled={busy}>
              Keep them
            </button>
          </div>
        </div>
      )}
      <ErrorBox error={error} />
      {done && (
        <p className="small" role="status">
          Forgotten:{" "}
          {done.cache_rows === null ? "this run keeps no cache" : `${done.cache_rows} cached records`},{" "}
          {done.log_cleared ? "the log file" : "no log file in this run"} and the recent list.{" "}
          {done.cases_kept === 1 ? "1 case file is" : `${done.cases_kept} case files are`} kept
          {done.cases_folder ? (
            <>
              {" "}
              in <span className="mono">{done.cases_folder}</span>
            </>
          ) : null}
          : delete a case from its page, or that folder yourself. Your own labels are kept too: remove one on the Labels page.
        </p>
      )}
      </div>
    </section>
  );
}
