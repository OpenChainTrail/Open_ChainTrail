// "Are these wallets connected?" (ADR-0115): paste a handful of Bitcoin addresses, and read the
// app's own conclusion, what it rests on, what was looked at and not counted, and what the
// answer does not say. A link opened from elsewhere fills the box and waits for the button: the
// lookups tell the data source about the addresses.

import { type FormEvent, useEffect, useRef, useState } from "react";
import { isMock, startTrace } from "../api/client";
import type { ConnectOthersView, ConnectView as Compared, ConnectWaveView, TraceProgress } from "../api/types";
import { Basis, ErrorBox, Id, LabelInline, Meter } from "../components/bits";
import { ConnectMap } from "../components/ConnectMap";
import { Why } from "../components/Why";
import {
  MAX_COMPARED,
  SIGN_NAMES,
  type Sign,
  activityText,
  compareProgressText,
  furtherOthers,
  headline,
  isStrong,
  limits,
  marks,
  outsiders,
  searchText,
  pastedAddresses,
  setAsideText,
  signText,
  signs,
  underHeadline,
  walletsText,
  withThese,
  waveText,
  withOthers,
} from "../lib/connect";
import { formatInt, formatUtc, plural } from "../lib/format";
import { askedHere } from "../lib/linkIntent";
import { privacyAnchor, whoSeesName } from "../lib/privacy";
import { go, href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { tasks } from "../lib/tasks";

/** Comparisons made in this window, newest last: Back opens them at once. */
const made = new Map<string, Compared>();
const KEPT = 6;

const taskKey = (addresses: string[]) => `connect:${addresses.join(",")}`;

export function ConnectView({ addresses, run }: { addresses: string[]; run: boolean }) {
  const key = addresses.join(",");
  const [text, setText] = useState(addresses.join("\n"));
  const [view, setView] = useState<{ key: string; view: Compared } | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [progress, setProgress] = useState<TraceProgress | null>(null);
  const [running, setRunning] = useState(false);
  /** Bumped by the button, so the same wallets can be compared again after an error. */
  const [again, setAgain] = useState(0);
  const stop = useRef<(() => void) | null>(null);
  const pressed = useRef(0);

  useEffect(() => setText(key.split(",").join("\n")), [key]);

  // The demo's box holds the wallets its made-up answer is about.
  useEffect(() => {
    if (!isMock || key) return;
    void import("../../fixtures/synthetic-btc_connect.json").then((f) =>
      setText((old) => old || f.default.addresses.filter((a) => a.asked).map((a) => a.address).join("\n")),
    );
  }, [key]);

  useEffect(() => {
    setError(null);
    setProgress(null);
    setRunning(false);
    const list = key ? key.split(",") : [];
    if (!run || list.length === 0) return;
    const force = again !== pressed.current;
    pressed.current = again;
    const kept = made.get(key);
    if (kept && !force) {
      setView({ key, view: kept });
      return;
    }
    const target = href({ page: "connect", addresses: list, run: true });
    const id = taskKey(list);
    const held = tasks.take<Compared>(id);
    const show = (v: Compared) => {
      made.delete(key);
      made.set(key, v);
      if (made.size > KEPT) made.delete(made.keys().next().value!);
      setView({ key, view: v });
    };
    if (held && "value" in held) {
      show(held.value);
      return;
    }
    if (!force && !isMock && !tasks.find(id) && !askedHere(target)) return;
    let live = true;
    let unwatch = () => {};
    try {
      const t = tasks.start<Compared>({
        key: id,
        kind: "compare",
        title: `${list.length} Bitcoin wallets`,
        href: target,
        run: (onProgress) => startTrace("btc_connect", { addresses: list }, onProgress),
        summary: headline,
      });
      setRunning(true);
      setProgress(t.progress());
      unwatch = t.watch((p) => live && setProgress(p));
      stop.current = t.stop;
      t.result
        .then(
          (v) => {
            if (live) show(v);
          },
          (e: unknown) => {
            if (live) setError(e);
          },
        )
        .finally(() => {
          if (live) setRunning(false);
        });
    } catch (e) {
      setError(e);
    }
    return () => {
      live = false;
      unwatch();
    };
  }, [key, run, again]);

  const found = pastedAddresses(text);
  const compare = (list: string[]) => {
    go({ page: "connect", addresses: list, run: true });
    if (list.join(",") === key && run) setAgain((n) => n + 1);
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (found.length >= 2 && found.length <= MAX_COMPARED) compare(found);
  };
  const shown = view && view.key === key && run ? view.view : null;
  const waiting = key !== "" && !shown && !running && !error;

  return (
    <div className="page">
      <div className="page-inner connect">
        <header style={{ display: "grid", gap: 6 }}>
          <h1>Are these wallets connected?</h1>
          <p className="lede muted">
            Paste Bitcoin addresses. ChainTrail reads what each of them did and looks for signs that one person holds them.
          </p>
        </header>
        <form className="panel connect-form" onSubmit={submit}>
          <label className="field">
            <span>Bitcoin addresses, 2 to {MAX_COMPARED}</span>
            <textarea
              className="mono"
              rows={Math.min(8, Math.max(4, found.length + 1))}
              value={text}
              onChange={(e) => setText(e.target.value)}
              placeholder="One on each line, or separated by commas"
              spellCheck={false}
              autoComplete="off"
              aria-describedby="connect-count"
            />
          </label>
          <div className="actions">
            <button type="submit" className="btn primary" disabled={running || found.length < 2 || found.length > MAX_COMPARED}>
              {running ? "Comparing…" : "Compare"}
            </button>
            <span id="connect-count" className="small muted" role="status">
              {found.length > MAX_COMPARED
                ? `${formatInt(found.length)} addresses: at most ${MAX_COMPARED} can be compared at once.`
                : waiting
                  ? `${plural(found.length, "address", "addresses")}. Press Compare to look them up.`
                  : plural(found.length, "address", "addresses")}
            </span>
            <a className="small" href={href({ page: "settings", section: privacyAnchor("bitcoin") })}>
              {whoSeesName("bitcoin")}
            </a>
          </div>
        </form>
        {running && (
          <div className="progress" role="status">
            <div className="track" />
            <span className="muted small">
              {progress ? compareProgressText(progress) : "Reading the wallets…"}{" "}
              <button type="button" className="linklike" onClick={() => stop.current?.()}>
                Stop
              </button>
            </span>
          </div>
        )}
        <ErrorBox error={error} />
        {shown && <Result view={shown} onCompare={compare} />}
      </div>
    </div>
  );
}

function Result({ view, onCompare }: { view: Compared; onCompare: (addresses: string[]) => void }) {
  const m = marks(view);
  const all = signs(view);
  const strong = all.filter(isStrong);
  const weak = all.filter((s) => !isStrong(s));
  const service = view.groups.some((g) => g.maybe_service);
  const left = limits(view, m);
  return (
    <>
      <section className="panel connect-answer" aria-labelledby="connect-head">
        <h2 id="connect-head">{headline(view)}</h2>
        {view.groups.length > 0 && (
          <p className="connect-level">
            {view.groups.map((g, i) => (
              <span key={g.members[0]}>
                {view.groups.length > 1 && `Group ${i + 1}: `}
                <Basis claim={g.claim} term /> {g.claim.kind !== "fact" && <Meter confidence={g.claim.confidence} term />}
              </span>
            ))}
          </p>
        )}
        <p>{underHeadline(view)}</p>
        {service && (
          <p className="callout">
            One of them looks like a service's wallet, such as an exchange's. Then the one owner can be that service, and the
            people behind the wallets can be different customers.
          </p>
        )}
        <ConnectMap view={view} />
      </section>

      {view.waves
        .filter((w) => w.others.length > 0)
        .map((w) => (
          <Wave key={`${w.to}-${w.from_time}`} view={view} wave={w} marks={m} onCompare={onCompare} />
        ))}

      {view.search && (
        <section className="panel connect-further">
          <h2>Further out</h2>
          <p>{searchText(view.search)}</p>
          {furtherOthers(view).map((o) => (
            <Others key={o.of[0]} view={view} others={o} marks={m} onCompare={onCompare} />
          ))}
        </section>
      )}

      {strong.length > 0 && (
        <section className="panel">
          <h2>What joins them</h2>
          <SignList signs={strong} marks={m} />
        </section>
      )}

      <section className="panel">
        <h2>The wallets</h2>
        <Wallets view={view} marks={m} />
      </section>

      {(weak.length > 0 || view.set_aside.length > 0) && (
        <section className="panel">
          <h2>What does not count as proof</h2>
          {weak.length > 0 && (
            <details className="fold" open={strong.length === 0}>
              <summary>{plural(weak.length, "weak sign")}: they dealt with each other, which joins nobody</summary>
              <SignList signs={weak} marks={m} />
            </details>
          )}
          {view.set_aside.length > 0 && (
            <details className="fold" open={strong.length === 0}>
              <summary>{plural(view.set_aside.length, "thing")} they share, looked at and left out</summary>
              <ul className="connect-signs">
                {view.set_aside.map((s) => (
                  <li key={`${s.why}-${"txid" in s ? s.txid : s.address}`}>
                    <p>{setAsideText(s, m)}</p>
                    <p className="small">
                      {"txid" in s ? (
                        <Id value={s.txid} short href={href({ page: "tx", txid: s.txid })} />
                      ) : (
                        <Id value={s.address} short href={href({ page: "address", address: s.address })} />
                      )}
                    </p>
                  </li>
                ))}
              </ul>
            </details>
          )}
        </section>
      )}

      <section className="connect-limits small muted" aria-label="What this does not say">
        {left.map((l) => (
          <p key={l}>{l}</p>
        ))}
        <p>
          How the wallets were picked matters: if they all came from one address's list of payments, sharing that address says
          nothing about them. Read from {view.source}. Links between the wallets outside the Bitcoin chain cannot be seen here.
        </p>
      </section>
    </>
  );
}

function Wave({ view, wave, marks: m, onCompare }: { view: Compared; wave: ConnectWaveView; marks: Map<string, string>; onCompare: (addresses: string[]) => void }) {
  const next = withOthers(view, wave);
  const added = next.length - view.addresses.filter((a) => a.asked).length;
  return (
    <section className="panel connect-wave">
      <h2>More wallets, probably of the same owner</h2>
      <p>
        {waveText(wave)} {walletsText(wave.asked, m)} {wave.asked.length === 1 ? "is" : "are"} among them. You did not paste the other {formatInt(wave.count - wave.asked.length)}.
      </p>
      <p className="small">
        They went to <Id value={wave.to} short href={href({ page: "address", address: wave.to })} />
      </p>
      {added > 0 && (
        <div className="actions">
          <button type="button" className="btn" onClick={() => onCompare(next)}>
            {added === wave.others.length ? `Add ${added === 1 ? "it" : `the ${added}`} and compare again` : `Add ${added} of them and compare again`}
          </button>
        </div>
      )}
      <details className="fold">
        <summary>{plural(wave.others.length, "other wallet")}</summary>
        <ul className="connect-others">
          {wave.others.map((a) => (
            <li key={a}>
              <Id value={a} href={href({ page: "address", address: a })} />
            </li>
          ))}
        </ul>
      </details>
    </section>
  );
}

/** The wallets strong signs lead to from some of those pasted, whether or not they lead to the others. */
function Others({ view, others: o, marks: m, onCompare }: { view: Compared; others: ConnectOthersView; marks: Map<string, string>; onCompare: (addresses: string[]) => void }) {
  const next = withThese(view, o.others);
  const added = next.length - view.addresses.filter((a) => a.asked).length;
  return (
    <details className="fold">
      <summary>
        {walletsText(o.of, m)}: {plural(o.count, "other wallet")}, probably of the same owner
      </summary>
      {added > 0 && (
        <div className="actions">
          <button type="button" className="btn" onClick={() => onCompare(next)}>
            {added === o.count ? `Add ${added === 1 ? "it" : `the ${added}`} and compare again` : `Add ${added} of them and compare again`}
          </button>
        </div>
      )}
      {o.count > o.others.length && <p className="small muted">The nearest {formatInt(o.others.length)}:</p>}
      <ul className="connect-others">
        {o.others.map((a) => (
          <li key={a}>
            <Id value={a} href={href({ page: "address", address: a })} />
          </li>
        ))}
      </ul>
    </details>
  );
}

function SignList({ signs: list, marks: m }: { signs: Sign[]; marks: Map<string, string> }) {
  return (
    <ul className="connect-signs">
      {list.map((s) => (
        <li key={`${s.kind}-${s.via ?? s.addresses.join()}`}>
          <h3>
            {SIGN_NAMES[s.kind]} {s.claim.kind !== "fact" && <Meter confidence={s.claim.confidence} term />}
          </h3>
          <p>{signText(s, m)}</p>
          <p className="small muted">
            {s.via && (
              <>
                The address: <Id value={s.via} short href={href({ page: "address", address: s.via })} />{" "}
              </>
            )}
            First on {formatUtc(s.time)}, {plural(s.txs, "transaction")}:{" "}
            {s.txids.slice(0, 4).map((t) => (
              <span key={t}>
                <Id value={t} short href={href({ page: "tx", txid: t })} copy={false} />{" "}
              </span>
            ))}
            {s.txs > 4 && `and ${formatInt(s.txs - 4)} more`}
          </p>
          <Why reasons={reasons(claimRule(s.claim)).map((r) => ({ ...r, signals: s.claim.kind === "inference" ? s.claim.evidence : [] }))} />
        </li>
      ))}
    </ul>
  );
}

function Wallets({ view, marks: m }: { view: Compared; marks: Map<string, string> }) {
  const out = new Set(outsiders(view));
  const group = new Map(view.groups.flatMap((g, i) => [...g.members, ...g.between].map((a) => [a, i + 1] as const)));
  const rows = view.addresses.filter((a) => a.asked || group.has(a.address));
  const place = (a: string) =>
    out.has(a) ? "Not joined to the others" : view.groups.length > 1 ? `Group ${group.get(a)}` : "In the group";
  return (
    <table className="ledger stack">
      <thead>
        <tr>
          <th>Wallet</th>
          <th>Address</th>
          <th>Conclusion</th>
          <th>Activity</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((a) => (
          <tr key={a.address}>
            <td data-label="Wallet">
              <strong>{m.get(a.address)}</strong>
            </td>
            <td data-label="Address">
              <Id value={a.address} block href={href({ page: "address", address: a.address })} />
              {a.labels.slice(0, 1).map((l) => (
                <LabelInline key={l.pack} label={l} />
              ))}
            </td>
            <td data-label="Conclusion">{a.asked ? place(a.address) : `Found between them${view.groups.length > 1 ? `, group ${group.get(a.address)}` : ""}`}</td>
            <td data-label="Activity">{activityText(a)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
