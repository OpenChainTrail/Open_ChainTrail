// "Are these wallets connected?" (ADR-0115): paste a handful of Bitcoin addresses, and read the
// app's own conclusion, what it rests on, what was looked at and not counted, and what the
// answer does not say. A link opened from elsewhere fills the box and waits for the button: the
// lookups tell the data source about the addresses.

import { type FormEvent, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { isMock, startTrace } from "../api/client";
import type { AccountChain, Chain, ConnectLinkView, ConnectOthersView, ConnectView as Compared, TraceProgress } from "../api/types";
import { ErrorBox, Id, LabelInline, Meter } from "../components/bits";
import { ConnectMap } from "../components/ConnectMap";
import {
  MAX_COMPARED,
  type Reach,
  USUAL_REACH,
  activityText,
  caution,
  furtherOthers,
  furtherReach,
  headline,
  isStrong,
  limits,
  marks,
  outsiders,
  ownerText,
  pastedAddresses,
  pastedChain,
  reachTime,
  readReach,
  setAsideText,
  signName,
  signWallets,
  spokenAnswer,
  walletsText,
  withThese,
} from "../lib/connect";
import { compareProgressText } from "../lib/connectProgress";
import { CHAIN_NAMES, isEvm } from "../lib/assets";
import { type FieldError, invalidProps, showFieldError } from "../lib/formError";
import { formatInt, formatUtc, plural } from "../lib/format";
import { askedHere } from "../lib/linkIntent";
import { privacyAnchor, whoSeesName } from "../lib/privacy";
import { type Route, go, href } from "../lib/route";
import { tasks } from "../lib/tasks";

/** Comparisons made in this window, newest last: Back opens them at once. */
const made = new Map<string, Compared>();
const KEPT = 6;

/** What a comparison is of: the wallets, and how far it looks. */
const keyOf = (addresses: string[], r: Reach, chain?: AccountChain) => `${chain ?? "bitcoin"}|${addresses.join(",")}|${r.wallets}|${r.steps}`;
/** The chains an 0x address can be meant on. */
const EVM_CHAINS: AccountChain[] = ["ethereum", "arbitrum", "optimism", "base"];
const addressHref = (chain: Chain, address: string) => href(chain === "bitcoin" ? { page: "address", address } : { page: "aaddress", chain, address });
const txHref = (chain: Chain, id: string) => href(chain === "bitcoin" ? { page: "tx", txid: id } : { page: "atx", chain, hash: id });
/** The link of a comparison; the usual limits are not written in it. */
const routeOf = (addresses: string[], r: Reach, chain?: AccountChain): Route => ({
  page: "connect",
  addresses,
  ...(chain ? { chain } : {}),
  ...(r.wallets !== USUAL_REACH.wallets ? { wallets: r.wallets } : {}),
  ...(r.steps !== USUAL_REACH.steps ? { steps: r.steps } : {}),
  run: true,
});

export function ConnectView({ addresses, run, wallets = USUAL_REACH.wallets, steps = USUAL_REACH.steps, chain }: { addresses: string[]; run: boolean; wallets?: number; steps?: number; chain?: AccountChain }) {
  const pasted = addresses.join(",");
  const key = keyOf(addresses, { wallets, steps }, chain);
  /** Which chain 0x addresses are meant on. */
  const [evm, setEvm] = useState<AccountChain>(chain && isEvm(chain) ? chain : "ethereum");
  const [text, setText] = useState(addresses.join("\n"));
  const [view, setView] = useState<{ key: string; view: Compared } | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [progress, setProgress] = useState<TraceProgress | null>(null);
  const [running, setRunning] = useState(false);
  /** Bumped by the button, so the same wallets can be compared again after an error. */
  const [reach, setReach] = useState({ wallets: String(wallets), steps: String(steps) });
  const [reachError, setReachError] = useState<FieldError | null>(null);
  const form = useRef<HTMLFormElement>(null);
  const [again, setAgain] = useState(0);
  const stop = useRef<(() => void) | null>(null);
  /** Compare was pressed here: the answer takes the focus when it comes. */
  const asked = useRef(false);
  const answer = useRef<HTMLDivElement>(null);
  /** "Edit the list" was pressed: the box stands above the answer again. */
  const [editing, setEditing] = useState(false);
  const pressed = useRef(0);

  useEffect(() => setText(pasted.split(",").join("\n")), [pasted]);
  // Another link in the same window names its own chain.
  useEffect(() => {
    if (chain && isEvm(chain)) setEvm(chain);
  }, [chain, pasted]);
  useEffect(() => {
    setReach({ wallets: String(wallets), steps: String(steps) });
    setReachError(null);
  }, [wallets, steps]);
  useEffect(() => showFieldError(form.current, reachError), [reachError]);

  // The demo's box holds the wallets its made-up answer is about.
  useEffect(() => {
    if (!isMock || pasted) return;
    void import("../../fixtures/synthetic-btc_connect.json").then((f) =>
      setText((old) => old || f.default.addresses.filter((a) => a.asked).map((a) => a.address).join("\n")),
    );
  }, [pasted]);

  useEffect(() => {
    setError(null);
    setProgress(null);
    setRunning(false);
    setEditing(false);
    const list = pasted ? pasted.split(",") : [];
    if (!run || list.length === 0) return;
    const force = again !== pressed.current;
    pressed.current = again;
    const kept = made.get(key);
    if (kept && !force) {
      setView({ key, view: kept });
      return;
    }
    const target = href(routeOf(list, { wallets, steps }, chain));
    const id = `connect:${key}`;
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
        title: `${list.length} ${CHAIN_NAMES[chain ?? "bitcoin"]} wallets`,
        href: target,
        run: (onProgress) =>
          chain
            ? startTrace("account_connect", { chain, addresses: list }, onProgress)
            : startTrace("btc_connect", { addresses: list, max_wallets: wallets, max_steps: steps }, onProgress),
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
  }, [key, pasted, wallets, steps, chain, run, again]);

  const found = pastedAddresses(text);
  const on = pastedChain(found, evm);
  const ready = found.length >= 2 && found.length <= MAX_COMPARED && on !== null;
  const compare = (list: string[], r: Reach = { wallets, steps }) => {
    const on = pastedChain(list, evm);
    const account = on && on !== "bitcoin" ? on : undefined;
    go(routeOf(list, r, account));
    if (keyOf(list, r, account) === key && run) setAgain((n) => n + 1);
  };
  const setLimit = (field: keyof Reach, value: string) => {
    setReach({ ...reach, [field]: value });
    setReachError(null);
  };
  const area = on === null || on === "bitcoin" ? "bitcoin" : on === "tron" ? "tron" : on === "ethereum" ? "ethereum" : "rollups";
  const typed = readReach(reach.wallets, reach.steps);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    // The button keeps the focus while it runs, and does nothing.
    if (running) return;
    if ("message" in typed) {
      setError(null);
      return setReachError(typed);
    }
    setReachError(null);
    asked.current = true;
    if (ready) compare(found, typed);
  };
  /** Asked from the answer, whose button goes away with it: the focus goes to Compare first, then to the new answer. */
  const compareFromAnswer = (list: string[], r?: Reach) => {
    flushSync(() => setEditing(true));
    form.current?.querySelector<HTMLButtonElement>('button[type="submit"]')?.focus();
    asked.current = true;
    compare(list, r);
  };
  const shown = view && view.key === key && run ? view.view : null;
  useEffect(() => {
    if (!shown || running || !asked.current) return;
    asked.current = false;
    // Only where the person has not moved on to something else meanwhile.
    if (document.activeElement === document.body || form.current?.contains(document.activeElement)) answer.current?.focus();
  }, [shown, running]);
  const stale = shown !== null && !running && (found.join(",") !== pasted || (on ?? "bitcoin") !== (chain ?? "bitcoin"));
  /** The answer is what the page is about: the box waits behind "Edit the list". */
  const folded = shown !== null && !editing && !running && !stale && !error;
  const edit = () => {
    flushSync(() => setEditing(true));
    form.current?.querySelector("textarea")?.focus();
  };
  const waiting = pasted !== "" && !shown && !running && !error;

  return (
    <div className="page">
      <div className="page-inner connect">
        {folded && (
          <div className="compared">
            <p>
              <span className="muted">{plural(addresses.length, `${CHAIN_NAMES[chain ?? "bitcoin"]} wallet`)} compared</span>{" "}
              <button type="button" className="linklike" onClick={edit}>
                Edit the list
              </button>
            </p>
            <a href={href({ page: "settings", section: privacyAnchor(area) })}>Who sees these lookups</a>
          </div>
        )}
        <header className={folded ? "sr-only" : "page-start"}>
          <h1>Are these wallets connected?</h1>
          <p className="lede muted">
            Paste addresses of one chain.
          </p>
        </header>
        <form className="panel connect-form" hidden={folded} ref={form} onSubmit={submit}>
          <label className="field">
            <span>Addresses of one chain, 2 to {MAX_COMPARED}</span>
            <textarea
              data-takes-ids
              className="mono"
              rows={Math.min(8, Math.max(4, found.length + 1))}
              value={text}
              onChange={(e) => {
                setText(e.target.value);
                setError(null);
              }}
              placeholder="One on each line, or separated by commas"
              spellCheck={false}
              autoComplete="off"
              aria-describedby="connect-count"
            />
          </label>
          {on !== null && isEvm(on) && (
            <label className="field">
              <span>These 0x addresses on</span>
              <select data-field="chain" value={evm} onChange={(e) => setEvm(e.target.value as AccountChain)}>
                {EVM_CHAINS.map((c) => (
                  <option key={c} value={c}>
                    {CHAIN_NAMES[c]}
                  </option>
                ))}
              </select>
            </label>
          )}
          {(on === null || on === "bitcoin") && (
          <details className="fold">
            <summary>
              How far to look{"message" in typed ? "" : `: up to ${plural(typed.wallets, "extra wallet")}, ${plural(typed.steps, "step")} out`}
            </summary>
            <div className="connect-reach">
              <label className="field">
                <span>Extra wallets to check, at most</span>
                <input
                  className="narrow"
                  data-field="wallets"
                  {...invalidProps(reachError, "wallets", "connect-reach-error")}
                  value={reach.wallets}
                  onChange={(e) => setLimit("wallets", e.target.value)}
                  placeholder={String(USUAL_REACH.wallets)}
                  inputMode="numeric"
                />
              </label>
              <label className="field">
                <span>Steps out from yours, at most</span>
                <input
                  className="narrow"
                  data-field="steps"
                  {...invalidProps(reachError, "steps", "connect-reach-error")}
                  value={reach.steps}
                  onChange={(e) => setLimit("steps", e.target.value)}
                  placeholder={String(USUAL_REACH.steps)}
                  inputMode="numeric"
                />
              </label>
            </div>
            {!("message" in typed) && <p className="small muted">This can take {reachTime(typed.wallets)}. Stop keeps what was found.</p>}
          </details>
          )}
          {reachError && (
            <p className="form-error" role="alert" id="connect-reach-error">
              {reachError.message}
            </p>
          )}
          <div className="actions">
            <button type="submit" className="btn primary" disabled={!running && !ready} aria-disabled={running}>
              {running ? "Comparing…" : "Compare"}
            </button>
            <span id="connect-count" className="small muted" role="status">
              {found.length > MAX_COMPARED
                ? `${formatInt(found.length)} addresses: at most ${MAX_COMPARED} can be compared at once.`
                : on === null
                  ? "These are addresses of different chains. Compare those of one chain at a time."
                : found.length < 2
                  ? `${plural(found.length, "address", "addresses")}. Paste at least two different ones.`
                  : waiting
                    ? `${plural(found.length, "address", "addresses")}. Press Compare to look them up.`
                    : plural(found.length, "address", "addresses")}
            </span>
            <a className="small" href={href({ page: "settings", section: privacyAnchor(area) })}>
              {whoSeesName(area)}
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
        {shown && (
          <p className="sr-only" role="status">
            {spokenAnswer(shown)}
          </p>
        )}
        {shown && isMock && <p className="small muted">Demo: made-up wallets.</p>}
        {stale && (
          <p className="callout" role="status">
            The list has changed. Press Compare for a new answer.
          </p>
        )}
        {shown && (
          <div className={stale ? "connect-result stale" : "connect-result"} ref={answer} tabIndex={-1}>
            <Result view={shown} onCompare={compareFromAnswer} onFurther={(r) => compareFromAnswer(addresses, r)} />
          </div>
        )}
      </div>
    </div>
  );
}

function Result({ view, onCompare, onFurther }: { view: Compared; onCompare: (addresses: string[]) => void; onFurther: (r: Reach) => void }) {
  const further = view.search && furtherReach(view.search);
  const m = marks(view);
  const care = caution(view);
  const left = limits(view, m);
  const others = furtherOthers(view);
  return (
    <>
      <section className="connect-answer" aria-labelledby="connect-head">
        <h2 id="connect-head">{headline(view)}</h2>
        {view.groups.map((g, i) => (
          <p className="connect-level" key={g.members[0]}>
            <strong>
              {view.groups.length > 1 && `Group ${i + 1}: `}
              {ownerText(view, g)}
            </strong>
            {g.claim.kind !== "fact" && <Meter confidence={g.claim.confidence} term whole />}
          </p>
        ))}
        {care && <p className="caution-line">{care}</p>}
        <ConnectMap view={view} />
        {(left.length > 0 || further) && (
          <div className="actions">
            {further && (
              <button type="button" className="btn" onClick={() => onFurther(further)}>
                Look further
              </button>
            )}
            <span className="small muted">
              {left.join(" ")}
              {further && ` Takes ${reachTime(further.wallets)}.`}
            </span>
          </div>
        )}
      </section>

      {others.length > 0 && (
        <section className="connect-further">
          <h2>More wallets</h2>
          {others.map((o) => (
            <Others key={o.of[0]} view={view} others={o} marks={m} onCompare={onCompare} />
          ))}
        </section>
      )}

      <div className="connect-folds">
        {(view.links.length > 0 || view.controls.length > 0) && (
          <details className="fold connect-payments">
            <summary>Each link</summary>
            <Links view={view} marks={m} />
          </details>
        )}
        {view.set_aside.length > 0 && (
          <details className="fold connect-aside">
            <summary>Shared, not counted</summary>
            <ul className="connect-others">
              {view.set_aside.map((s) => (
                <li key={`${s.why}-${"txids" in s ? s.txids[0] : s.address}`}>
                  {setAsideText(s, m)}{" "}
                  {"txids" in s ? <TxList chain={view.chain} txids={s.txids} count={s.tx_count} /> : <Id value={s.address} short href={addressHref(view.chain, s.address)} />}
                </li>
              ))}
            </ul>
          </details>
        )}
        <details className="fold connect-wallets">
          <summary>The wallets in full</summary>
          <Wallets view={view} marks={m} />
        </details>
      </div>
    </>
  );
}

/** The wallets strong signs lead to from some of those pasted, whether or not they lead to the others. */
function Others({ view, others: o, marks: m, onCompare }: { view: Compared; others: ConnectOthersView; marks: Map<string, string>; onCompare: (addresses: string[]) => void }) {
  const low = o.claim.kind !== "fact" && o.claim.confidence === "low";
  const next = withThese(view, o.others);
  const added = next.length - view.addresses.filter((a) => a.asked).length;
  return (
    <div className="connect-more">
      <p className="connect-level">
        <strong>
          {walletsText(o.of, m)} {o.of.length === 1 ? "is" : "are"} {low ? "possibly connected" : "connected"} to {plural(o.count, "more wallet")}
        </strong>
        {o.claim.kind !== "fact" && <Meter confidence={o.claim.confidence} term whole />}
      </p>
      <ul className="connect-others">
        {o.others.slice(0, 3).map((a) => (
          <li key={a}>
            <Id value={a} href={addressHref(view.chain, a)} />
          </li>
        ))}
      </ul>
      {o.others.length > 3 && (
        <details className="fold">
          <summary>{o.count > o.others.length ? `The nearest ${formatInt(o.others.length)}` : `All ${formatInt(o.others.length)}`}</summary>
          <ul className="connect-others">
            {o.others.slice(3).map((a) => (
              <li key={a}>
                <Id value={a} href={addressHref(view.chain, a)} />
              </li>
            ))}
          </ul>
        </details>
      )}
      {added > 0 && (
        <button type="button" className="btn" onClick={() => onCompare(next)}>
          {added === o.count ? `Add ${added === 1 ? "it" : `the ${added}`} and compare again` : `Add ${added} of them and compare again`}
        </button>
      )}
    </div>
  );
}

/** The first four of `count` transactions. */
function TxList({ chain, txids, count }: { chain: Chain; txids: string[]; count: number }) {
  return (
    <>
      {txids.slice(0, 4).map((t) => (
        <span key={t}>
          <Id value={t} short href={txHref(chain, t)} copy={false} />{" "}
        </span>
      ))}
      {count > 4 && `and ${formatInt(count - 4)} more`}
    </>
  );
}

/** Every link as a row: what the picture shows, with its transactions. */
function Links({ view, marks: m }: { view: Compared; marks: Map<string, string> }) {
  const row = (s: ConnectLinkView) => (
    <tr key={`${s.kind}-${s.via ?? ""}-${s.wallets.join()}`}>
      <td data-label="What">
        <strong>{signName(s)}</strong>
      </td>
      <td data-label="Wallets">{signWallets(s, m)}</td>
      <td data-label="Connects them">{isStrong(s) ? s.claim.kind === "fact" ? "Yes" : <Meter confidence={s.claim.confidence} term /> : "No"}</td>
      <td data-label="Date">{formatUtc(s.time).slice(0, 10)}</td>
      <td data-label="Transactions">
        <TxList chain={view.chain} txids={s.txids} count={s.tx_count} />
        {s.via && (
          <div>
            {s.kind === "one_key" ? "Key" : "Into"} <Id value={s.via} short href={addressHref(view.chain, s.via)} copy={false} />
          </div>
        )}
      </td>
    </tr>
  );
  return (
    <table className="ledger stack">
      <thead>
        <tr>
          <th>What</th>
          <th>Wallets</th>
          <th>Connects them</th>
          <th>Date</th>
          <th>Transactions</th>
        </tr>
      </thead>
      <tbody>
        {view.controls.map((c) => (
          <tr key={`${c.holder}-${c.over}`}>
            <td data-label="What">
              <strong>Full control</strong>
            </td>
            <td data-label="Wallets">
              Wallet {m.get(c.holder)} over wallet {m.get(c.over)}
            </td>
            <td data-label="Connects them">On-chain fact</td>
            <td data-label="Date">Now</td>
            <td data-label="Transactions">{c.own_key ? "Its own key has it too" : "Its own key does not have it"}</td>
          </tr>
        ))}
        {[...view.links.filter(isStrong), ...view.links.filter((s) => !isStrong(s))].map(row)}
      </tbody>
    </table>
  );
}

function Wallets({ view, marks: m }: { view: Compared; marks: Map<string, string> }) {
  const out = new Set(outsiders(view));
  const group = new Map(view.groups.flatMap((g, i) => [...g.members, ...g.between].map((a) => [a, i + 1] as const)));
  const rows = view.addresses.filter((a) => a.asked || group.has(a.address));
  const place = (a: string) => {
    const says = [
      ...view.controls.filter((c) => c.holder === a).map((c) => `Full control over wallet ${m.get(c.over)}`),
      ...view.controls.filter((c) => c.over === a).map((c) => `Under wallet ${m.get(c.holder)}'s full control`),
    ];
    return (out.has(a) && says.length > 0 ? says : [joins(a), ...says]).join(". ");
  };
  const joins = (a: string) =>
    out.has(a) ? "Not connected" : view.groups.length > 1 ? `Group ${group.get(a)}` : "Connected";
  return (
    <table className="ledger stack">
      <thead>
        <tr>
          <th>Wallet</th>
          <th>Address</th>
          <th>Result</th>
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
              <Id value={a.address} block href={addressHref(view.chain, a.address)} />
              {a.labels.slice(0, 1).map((l) => (
                <LabelInline key={l.pack} label={l} />
              ))}
            </td>
            <td data-label="Result">{a.asked ? place(a.address) : `Found between them${view.groups.length > 1 ? `, group ${group.get(a.address)}` : ""}`}</td>
            <td data-label="Activity">{activityText(a)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
