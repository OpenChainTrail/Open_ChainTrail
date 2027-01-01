import { SecretGuard } from "./components/SecretGuard";
import { pasteHint } from "./lib/pasteHint";
import { type MouseEvent, useEffect, useId, useRef, useState } from "react";
import { call, isMock } from "./api/client";
import type { StatusView } from "./api/types";
import { StatusContext } from "./components/Advanced";
import { ErrorBox } from "./components/bits";
import { LookingUp } from "./components/LookingUp";
import { CaseProvider } from "./components/CaseNotes";
import { Search } from "./components/Search";
import { Shortcuts } from "./components/Shortcuts";
import { TaskCount, TaskStrip } from "./components/TaskStrip";
import { laterPage, whenIdle } from "./components/LaterPage";
import { WatchNotice } from "./components/Watch";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { useCurrentCase } from "./lib/cases";
import { extractId, formatInt, formatUtcTime } from "./lib/format";
import { storeLevel, useAdvanced } from "./lib/level";
import { addRecent, recentEntry } from "./lib/recent";
import { go, href, pageKey, pageTitle, useRoute } from "./lib/route";
import { useSaveStatus } from "./lib/saveStatus";
import { tasks } from "./lib/tasks";
import { keepWatching } from "./lib/watch";
import type { AccountAddressView } from "./views/AccountAddressView";
import { AccountTraceView } from "./views/AccountTraceView";
import type { AccountTxView } from "./views/AccountTxView";
import type { AddressView } from "./views/AddressView";
import type { CaseTraceView } from "./views/CaseTraceView";
import { Home } from "./views/Home";
import { TraceView } from "./views/TraceView";
import type { TxView } from "./views/TxView";

// Every page but the first and a trace: read apart from the app's own code, so that it starts sooner,
// and fetched while the window has nothing to do.
const AccountTx = laterPage<Parameters<typeof AccountTxView>[0]>(() => import("./views/AccountTxView").then((m) => m.AccountTxView));
const Tx = laterPage<Parameters<typeof TxView>[0]>(() => import("./views/TxView").then((m) => m.TxView));
const Address = laterPage<Parameters<typeof AddressView>[0]>(() => import("./views/AddressView").then((m) => m.AddressView));
const AccountAddress = laterPage<Parameters<typeof AccountAddressView>[0]>(() => import("./views/AccountAddressView").then((m) => m.AccountAddressView));
const SavedTrace = laterPage<Parameters<typeof CaseTraceView>[0]>(() => import("./views/CaseTraceView").then((m) => m.CaseTraceView));
const Accuracy = laterPage(() => import("./views/AccuracyView").then((m) => m.AccuracyView));
const Labels = laterPage(() => import("./views/LabelsView").then((m) => m.LabelsView));
const Connect = laterPage(() => import("./views/ConnectView").then((m) => m.ConnectView));
const Settings = laterPage<{ section?: string; version: string | null }>(() => import("./views/SettingsView").then((m) => m.SettingsView));
const Glossary = laterPage<{ term?: string }>(() => import("./views/GlossaryView").then((m) => m.GlossaryView));
const Cases = laterPage(() => import("./views/CasesView").then((m) => m.CasesView));
const Case = laterPage<{ id: string }>(() => import("./views/CaseView").then((m) => m.CaseView));
const LATER = [Tx, AccountTx, Address, AccountAddress, SavedTrace, Labels, Settings, Accuracy, Connect, Glossary, Cases, Case];

function Logo() {
  return (
    <svg viewBox="0 0 32 32" aria-hidden="true">
      <rect width="32" height="32" rx="7" fill="var(--ink)" />
      <path d="M9 21 L16 11 L23 18.5" fill="none" stroke="var(--surface)" strokeWidth="2.2" strokeLinecap="round" />
      <path d="M16 11 L19.5 24" stroke="var(--muted)" strokeWidth="1.4" strokeLinecap="round" />
      <circle cx="9" cy="21" r="3" fill="var(--surface)" />
      <circle cx="16" cy="11" r="2.5" fill="var(--surface)" />
      <circle cx="23" cy="18.5" r="3.4" fill="var(--amber)" />
      <circle cx="23" cy="18.5" r="1.4" fill="var(--ink)" />
    </svg>
  );
}

/** Whether changes to cases reached the case files: shown once something was written. */
function SaveIndicator() {
  const s = useSaveStatus();
  if (s.state === "idle") return null;
  // 24-hour UTC, as every other time in the app (before: "Saved 05:58 AM" was local and 12-hour).
  const time = (at: number) => formatUtcTime(at / 1000);
  return (
    <span
      className={`save-status save-${s.state}`}
      role="status"
      title={s.state === "failed" ? s.message : "Changes to cases are written to the case files on this computer"}
    >
      {s.state === "saving" && "Saving…"}
      {s.state === "saved" && `Saved ${time(s.at)}`}
      {s.state === "failed" && `Not saved (${time(s.at)}): ${s.message}`}
    </span>
  );
}

/** Standard or Advanced view (lib/level.ts): how much technical detail is shown. */
function LevelSwitch() {
  const advanced = useAdvanced();
  return (
    <button
      type="button"
      className="level-switch"
      role="switch"
      aria-checked={advanced}
      title="Advanced adds the timeline, a check by a second source, exact amounts and block numbers, and the record of a trace. It changes only what is shown, never a trace or what is saved."
      onClick={() => storeLevel(advanced ? "standard" : "advanced")}
    >
      <span className="level-track" aria-hidden="true">
        <i />
      </span>
      Advanced
    </button>
  );
}

/** Compare wallets, Glossary, Accuracy and Settings under one "More" button (ADR-0055: fewer words on every
 * page). The list stays in the page, hidden while closed, so the button's aria-controls names
 * it; it closes on a choice, Escape or a click elsewhere. */
function MoreMenu({ current, status }: { current: boolean; status: StatusView | null }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const list = useId();
  const route = useRoute();
  useEffect(() => setOpen(false), [route]);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      if (box.current && !box.current.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("pointerdown", away);
    return () => window.removeEventListener("pointerdown", away);
  }, [open]);
  const link = (page: "connect" | "glossary" | "accuracy" | "settings", name: string) => (
    <a href={href({ page })} aria-current={route.page === page ? "page" : undefined} onClick={() => setOpen(false)}>
      {name}
    </a>
  );
  return (
    <div
      className="nav-more"
      ref={box}
      onKeyDown={(e) => {
        if (e.key === "Escape" && open) {
          setOpen(false);
          box.current?.querySelector("button")?.focus();
        }
      }}
    >
      <button
        type="button"
        className={current ? "nav-more-open current" : "nav-more-open"}
        aria-expanded={open}
        aria-controls={list}
        onClick={() => setOpen((o) => !o)}
      >
        More <span aria-hidden="true">▾</span>
      </button>
      <div id={list} className="nav-more-list" hidden={!open}>
        {link("connect", "Compare wallets")}
        {link("glossary", "Glossary")}
        {link("accuracy", "Accuracy")}
        {link("settings", "Settings")}
        {status && (
          <span className="nav-more-status" title={`Data from ${status.provider}`}>
            {formatInt(status.labelled_addresses)} labelled addresses
          </span>
        )}
      </div>
    </div>
  );
}

/** The skip link moves the focus without touching the address: routes live in the hash. */
function skipToMain(e: MouseEvent<HTMLAnchorElement>) {
  e.preventDefault();
  document.getElementById("main")?.focus();
}

export function App() {
  const route = useRoute();
  // Which box the failed look-up came from: the start page's own box shows it under itself;
  // the top bar's shows it at the top of the page, under the bar.
  const [searchError, setSearchError] = useState<{ error: unknown; from: "top" | "home"; again?: () => void } | null>(null);
  const [status, setStatus] = useState<StatusView | null>(null);
  // The look-up that is running: said at once beside its box, never asked twice.
  const [looking, setLooking] = useState<{ query: string; from: "top" | "home" } | null>(null);
  const current = useCurrentCase();

  useEffect(() => {
    call("status", {}).then(setStatus, () => setStatus(null));
  }, []);

  useEffect(() => keepWatching(), []);

  useEffect(() => whenIdle(() => LATER.forEach((x) => x.fetch())), []);

  // Only the latest look-up answers: a slow answer to an earlier one is dropped
  // (before: a typo's "no transaction has this id" showed on the next attempt).
  const lookups = useRef(0);
  const stopLooking = () => {
    lookups.current++;
    setLooking(null);
  };
  // Another page: what was looked up before it no longer answers (it would take the person away
  // from the page they chose since).
  useEffect(() => {
    setSearchError(null);
    stopLooking();
  }, [route]);
  // The window's title names the page.
  const title = pageTitle(route);
  useEffect(() => {
    document.title = title;
  }, [title]);
  // Another page: when the link that was used went with the old page, the focus would fall to
  // the start of the document; it goes to the page's content instead, and the page is named
  // in the status line. A page that took the focus itself keeps it.
  const key = pageKey(route);
  const shownKey = useRef(key);
  const [pageSaid, setPageSaid] = useState("");
  useEffect(() => {
    if (shownKey.current === key) return;
    shownKey.current = key;
    const active = document.activeElement;
    if (!active || active === document.body || !active.isConnected) document.getElementById("main")?.focus({ preventScroll: true });
    setPageSaid(title);
  }, [key, title]);
  // Closing or reloading the window stops every trace and check that is running (leaving a
  // page does not: they stay listed in the strip at the bottom, ADR-0036 stage 6).
  useEffect(() => {
    const leave = () => tasks.stopAll();
    window.addEventListener("pagehide", leave);
    return () => window.removeEventListener("pagehide", leave);
  }, []);
  // Addresses, transactions and traces opened, for the list on the start page.
  useEffect(() => {
    const e = recentEntry(route);
    if (e) addRecent(e);
  }, [route]);

  const lookup = async (text: string, from: "top" | "home" = "top", own = false) => {
    // Explorer links are accepted: the transaction id or address is taken from them.
    const q = extractId(text);
    // Pressed again while the same id is looked up: one request is enough.
    if (q && looking?.query === q) return;
    const mine = ++lookups.current;
    setSearchError(null);
    // What the text alone shows to be wrong is said at once, and nothing is asked.
    const wrong = pasteHint(q);
    if (wrong) {
      setLooking(null);
      return setSearchError({ error: new Error(wrong), from });
    }
    setLooking(q ? { query: q, from } : null);
    if (!q) return;
    try {
      const r = await call("resolve", { query: q });
      if (mine !== lookups.current) return;
      if (r.kind === "transaction") {
        // Bitcoin and Tron ids look alike: the service says which chain has it.
        if (r.chain === "bitcoin") go({ page: "tx", txid: r.txid, own });
        else go({ page: "atx", chain: r.chain, hash: r.txid, own });
      } else if (!r.supported) go({ page: "labels", address: r.address });
      else if (r.chain === "bitcoin") go({ page: "address", address: r.address, own });
      else go({ page: "aaddress", chain: r.chain, address: r.address, own });
    } catch (err) {
      if (mine === lookups.current) setSearchError({ error: err, from, again: () => void lookup(text, from, own) });
    } finally {
      if (mine === lookups.current) setLooking(null);
    }
  };

  let page;
  switch (route.page) {
    case "home":
      page = <Home unknownLink={route.unknown === true} onLookup={(q, own) => void lookup(q, "home", own)} lookupError={searchError?.from === "home" ? searchError.error : null} onRetry={searchError?.again} looking={looking?.from === "home" ? looking.query : null} onStop={stopLooking} />;
      break;
    case "address":
      page = <Address.Page key={route.address} address={route.address} own={route.own === true} />;
      break;
    case "tx":
      page = <Tx.Page key={route.txid} txid={route.txid} own={route.own === true} />;
      break;
    case "trace":
      page = <TraceView params={route.params} />;
      break;
    case "atx":
      page = <AccountTx.Page key={`${route.chain}:${route.hash}`} chain={route.chain} hash={route.hash} own={route.own === true} />;
      break;
    case "atrace":
      page = <AccountTraceView key={route.chain} chain={route.chain} params={route.params} />;
      break;
    case "aaddress":
      page = <AccountAddress.Page key={`${route.chain}:${route.address}`} chain={route.chain} address={route.address} own={route.own === true} />;
      break;
    case "labels":
      page = (
        <Labels.Page
          key={`${route.chain ?? ""}:${route.address ?? ""}:${route.withdrawal ?? ""}`}
          address={route.address}
          chain={route.chain}
          withdrawal={route.withdrawal}
        />
      );
      break;
    case "settings":
      page = <Settings.Page section={route.section} version={status?.version ?? null} />;
      break;
    case "glossary":
      page = <Glossary.Page key={route.term ?? ""} term={route.term} />;
      break;
    case "accuracy":
      page = <Accuracy.Page key={route.row ?? ""} row={route.row} />;
      break;
    case "connect":
      page = <Connect.Page addresses={route.addresses ?? []} run={route.run === true} wallets={route.wallets} steps={route.steps} chain={route.chain} />;
      break;
    case "cases":
      page = <Cases.Page />;
      break;
    case "case":
      page = <Case.Page key={route.id} id={route.id} />;
      break;
    case "ctrace":
      page = <SavedTrace.Page key={`${route.id}/${route.trace}/${route.lead ?? ""}`} id={route.id} trace={route.trace} lead={route.lead} />;
      break;
  }
  const casePage = route.page === "cases" || route.page === "case" || route.page === "ctrace";

  return (
    <div className="app">
      <a className="skip-link" href="#main" onClick={skipToMain}>
        Skip to content
      </a>
      <header className="app-header">
        {isMock && (
          <p className="mock-banner" role="note">
            {/* One line at 1024 px. */}
            Demo, no network: recorded traces and court cases; other Ethereum and Tron answers are made up, and any id
            shows a recorded trace.
          </p>
        )}
        {(status?.warnings?.length ?? 0) > 0 && (
          <div className="mock-banner" role="alert">
            {status!.warnings!.map((w) => (
              <p key={w} style={{ margin: 0 }}>
                {w}
              </p>
            ))}
          </div>
        )}
        <WatchNotice home={route.page === "home"} />
        <div className="topbar">
          <a className="brand" href={href({ page: "home" })}>
            <Logo />
            OpenChainTrail
          </a>
          {/* The start page's big box is its search: one box there, not two. */}
          {route.page === "home" ? <span className="topbar-fill" aria-hidden="true" /> : <Search onLookup={(q) => void lookup(q)} page={href(route)} looking={looking?.from === "top" ? looking.query : null} />}
          <nav className="nav" aria-label="Main">
            <a
              href={href({ page: "trace", params: null })}
              aria-current={route.page === "trace" || route.page === "atrace" ? "page" : undefined}
            >
              Trace
            </a>
            <a href={href({ page: "cases" })} aria-current={casePage ? "page" : undefined}>
              Cases
            </a>
            <a href={href({ page: "labels" })} aria-current={route.page === "labels" ? "page" : undefined}>
              Labels
            </a>
            {/* Settings is marked on its own button beside, so More is not the current page twice (ADR-0085). */}
            <MoreMenu current={route.page === "connect" || route.page === "glossary" || route.page === "accuracy"} status={status} />
          </nav>
          <LevelSwitch />
          <Shortcuts />
          {/* Settings, where the keys and the theme are, one click away (also under More). */}
          <a
            className="btn subtle settings-open"
            href={href({ page: "settings" })}
            aria-current={route.page === "settings" ? "page" : undefined}
            title="Settings: keys, appearance, privacy and updates"
          >
            <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
              <path
                d="M8.6 1.5h2.8l.4 2.3 1.6.7 1.9-1.4 2 2-1.4 1.9.7 1.6 2.3.4v2.8l-2.3.4-.7 1.6 1.4 1.9-2 2-1.9-1.4-1.6.7-.4 2.3H8.6l-.4-2.3-1.6-.7-1.9 1.4-2-2 1.4-1.9-.7-1.6-2.3-.4V8.6l2.3-.4.7-1.6-1.4-1.9 2-2 1.9 1.4 1.6-.7z"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.5"
                strokeLinejoin="round"
              />
              <circle cx="10" cy="10" r="2.8" fill="none" stroke="currentColor" strokeWidth="1.5" />
            </svg>
            <span className="sr-only">Settings</span>
          </a>
          {/* On the case's own pages the breadcrumb names it, so the bar stays one row at 1024 px (ADR-0085). */}
          {current && !((route.page === "case" || route.page === "ctrace") && route.id === current.id) && (
            <a
              className="current-case"
              href={href({ page: "case", id: current.id })}
              title="The case new traces and notes go into. Open it to change cases."
            >
              Case: <strong>{current.title}</strong>
            </a>
          )}
          <TaskCount />
          <SaveIndicator />
        </div>
      </header>
      <main id="main" className="app-main" tabIndex={-1}>
        {/* Another page: the notice goes with the page it was for. */}
        <SecretGuard key={href(route)} />
        {looking?.from === "top" && route.page !== "home" ? (
          <div className="search-error">
            <LookingUp key={looking.query} query={looking.query} onStop={stopLooking} />
          </div>
        ) : null}
        {searchError?.from === "top" && route.page !== "home" ? (
          <div className="search-error">
            <ErrorBox error={searchError.error} onRetry={searchError.again} />
          </div>
        ) : null}
        {/* Notes on addresses and transactions go into the current case; case pages provide
          their own case. */}
        <StatusContext.Provider value={status}>
          {/* A page that fails to draw shows its error here; moving on to another page resets it. */}
          <ErrorBoundary reset={href(route)}>{casePage ? page : <CaseProvider id={current?.id}>{page}</CaseProvider>}</ErrorBoundary>
        </StatusContext.Provider>
      </main>
      <p className="sr-only sr-fixed" role="status">
        {pageSaid}
      </p>
      <TaskStrip />
    </div>
  );
}
