import { CODE_DATE, ageText } from "../lib/updateCheck";
import { useEffect, useId, useRef, useState } from "react";
import { isMock } from "../api/client";
import type { AccountTxView, SettingsView } from "../api/types";
import { KeySetup } from "../components/KeySetup";
import { LabelLine, useLabelUpdates } from "../components/LabelUpdate";
import { NewerVersion } from "../components/UpdateCheck";
import { ScamStart } from "../components/ScamStart";
import { Search } from "../components/Search";
import { WatchedList } from "../components/Watch";
import { isEvm } from "../lib/assets";
import { useKeys } from "../components/useKeys";
import { labelsComeApart } from "../lib/labelUpdate";
import { CHAIN_NAMES } from "../lib/assets";
import { shortId } from "../lib/format";
import { type RecentKind, clearRecent, formatAgo, useRecent } from "../lib/recent";
import { type AccountTraceParams, type Route, href } from "../lib/route";

/** Demo mode only: Ethereum and Tron pages on made-up data (fixtures/synthetic-*.json). */
function useAccountDemos(): { title: string; text: string; route: Route }[] {
  const [demos, setDemos] = useState<{ title: string; text: string; route: Route }[]>([]);
  useEffect(() => {
    if (!isMock) return;
    void Promise.all([
      import("../../fixtures/synthetic-eth_tx_payment.json"),
      import("../../fixtures/synthetic-eth_tx_swap.json"),
      import("../../fixtures/synthetic-tron_tx_payment.json"),
    ]).then(([pay, swap, tron]) => {
      const p = pay.default as unknown as AccountTxView;
      const t = tron.default as unknown as AccountTxView;
      const seed = (tx: AccountTxView, direction: "forward" | "backward"): Route => ({
        page: "atrace",
        chain: tx.chain,
        params: {
          chain: tx.chain,
          hash: tx.hash,
          to: tx.transfers[0]!.to,
          token: tx.transfers[0]!.asset.contract ?? undefined,
          direction,
          run: true,
        },
      });
      setDemos([
        {
          title: "Ethereum: a USDT payment followed onward",
          text: "Through a mixed wallet, a DEX swap into ETH, a deposit address, a contract and a busy wallet.",
          route: seed(p, "forward"),
        },
        {
          title: "Ethereum: where the payer's USDT came from",
          text: "Back through a swap (ETH given for USDT) to an exchange, and a credit without a transfer.",
          route: seed(p, "backward"),
        },
        {
          title: "Ethereum: a swap transaction",
          text: "Every transfer in it, with trace actions per transfer.",
          route: { page: "atx", chain: "ethereum", hash: (swap.default as unknown as AccountTxView).hash },
        },
        {
          title: "Tron: a USDT (TRC-20) payment followed onward",
          text: "To a labelled exchange and a deposit address that sweeps to a busy wallet.",
          route: seed(t, "forward"),
        },
        {
          title: "Tron: where it came from",
          text: "Back to newly issued USDT.",
          route: seed(t, "backward"),
        },
      ]);
    });
  }, []);
  return demos;
}

/** Cases documented in US court filings; the traces reproduce them (docs/TRACING.md §7). */
const BTC_EXAMPLES = [
  {
    title: "Colonial Pipeline ransom",
    when: "Bitcoin, 2021",
    text: "Follow the ransom to the address the FBI seized 63.7 BTC from (seizure affidavit, ¶¶ 30–33).",
    params: {
      txid: "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264",
      vout: 1,
      direction: "forward" as const,
      // As far as the seizure address: steps where only change moved on are not counted (ADR-0141).
      maxHops: 2,
      run: true,
    },
  },
  {
    title: "Silk Road “Individual X”",
    when: "Bitcoin, 2020",
    text: "Trace 69,370 BTC back to the two addresses the forfeiture complaint says received it from Silk Road (¶¶ 15–17).",
    params: {
      txid: "3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd",
      vout: 0,
      direction: "backward" as const,
      // As the golden case: seizure → self-transfer → the 2015 peel step (no hop) → the
      // 2013 transfer (3 hops).
      maxHops: 3,
      maxTxs: 25,
      run: true,
    },
  },
  {
    title: "Lazarus Group exchange hack",
    when: "Bitcoin, 2018",
    text: "Follow 3,800 BTC down an automated peel chain into the launderers' exchange accounts, which OFAC later listed (forfeiture complaint 1:20-cv-00606, ¶ 44). About a minute the first time.",
    params: {
      txid: "7e5e0fe385dc7d1659b4cb091229ce697efb551faf26a036ea5d2a414617d3a8",
      vout: 1,
      direction: "forward" as const,
      run: true,
    },
  },
];

/** Ethereum and Tron cases from US court filings (docs/TRACING.md §7). */
const ACCOUNT_EXAMPLES: { title: string; when: string; text: string; params: AccountTraceParams }[] = [
  {
    title: "Exchange 10 hack",
    when: "Ethereum, 2019",
    text: "Follow 194,591 stolen USDT through Defendant Properties 170 and 171 to a busy wallet the complaint calls an exchange's (forfeiture complaint 1:20-cv-02396, ¶¶ 50, 59).",
    params: {
      chain: "ethereum",
      hash: "0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b",
      to: "0x8bb65fb263585d04a139d4213cc6a96637fd1fc5",
      token: "0xdac17f958d2ee523a2206206994597c13d831ec7",
      direction: "forward",
      maxHops: 3,
      maxAddresses: 20,
      min: "1",
      run: true,
    },
  },
  {
    title: "al-Qassam Brigades donations",
    when: "Tron, 2025",
    text: "Follow 43,700 USDT from Target Property 36 to the two addresses the affidavit calls Binance deposit addresses, past dust from look-alike addresses (seizure affidavit, ¶ 76). The app names them only where a label does.",
    params: {
      chain: "tron",
      hash: "06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23",
      to: "TL192dbA29m2pyaug7m7gHCurzGbzFnLEx",
      token: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
      direction: "forward",
      maxHops: 3,
      maxAddresses: 20,
      run: true,
    },
  },
  {
    title: "USDT seized by the SDNY",
    when: "Tron, 2025, traced back",
    text: "Trace 12.5M USDT in a frozen address back through a pass-through to the “Entity A” address (verified complaint, ¶ 51c). About two minutes the first time.",
    params: {
      chain: "tron",
      hash: "80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6",
      to: "TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d",
      token: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
      direction: "backward",
      maxHops: 3,
      maxAddresses: 20,
      run: true,
    },
  },
];

/** The documented cases the demo (`?mock=1`) has a recording of; any other seed would open
 * an unrelated recording there, so the demo leaves those cards out and says so. */
const DEMO_RECORDED = new Set([
  "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264",
  "3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd",
  "0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b",
  "06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23",
  "80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6",
]);

const EXAMPLES: { title: string; when: string; text: string; route: Route; needsKey?: boolean; demo: boolean }[] = [
  ...BTC_EXAMPLES.map((e) => ({
    title: e.title,
    when: e.when,
    text: e.text,
    route: { page: "trace", params: e.params } as Route,
    demo: DEMO_RECORDED.has(e.params.txid),
  })),
  ...ACCOUNT_EXAMPLES.map((e) => ({
    title: e.title,
    when: e.when,
    text: e.text,
    demo: DEMO_RECORDED.has(e.params.hash),
    route: { page: "atrace", chain: e.params.chain, params: e.params } as Route,
    needsKey: isEvm(e.params.chain),
  })),
];

/** What can be traced right now, and the one free key the rest needs, set up in place
 * (ADR-0042): a first run should not start with a wall of settings. */
function Readiness({ keys }: { keys: SettingsView }) {
  const [open, setOpen] = useState(false);
  const evmReady = keys.alchemy_key_set;
  const setup = useRef<HTMLDivElement>(null);
  // The steps open below the list, often out of view: bring them in.
  useEffect(() => {
    if (open) setup.current?.scrollIntoView?.({ behavior: "smooth", block: "start" });
  }, [open]);
  return (
    <section className="readiness" aria-labelledby="ready-head">
      <h2 id="ready-head" className="sr-only">
        What you can trace now
      </h2>
      <ul className="readiness-list">
        <li className="readiness-ready" title="No key or account needed.">
          <strong>Bitcoin</strong>
          <span className="readiness-state">Ready</span>
        </li>
        <li
          className="readiness-ready"
          title={keys.trongrid_key_set ? "No key needed." : "No key needed. A free TronGrid key (in Settings) makes long traces faster."}
        >
          <strong>Tron</strong>
          <span className="readiness-state">Ready</span>
        </li>
        <li
          className={evmReady ? "readiness-ready" : "readiness-needs"}
          title={evmReady ? "Read with your Alchemy key." : "A free Alchemy key, a few minutes to get. No card needed."}
        >
          <strong>Ethereum, Arbitrum, OP Mainnet, Base</strong>
          <span className="readiness-state">{evmReady ? "Ready" : "Needs one free key"}</span>
          {!evmReady && !open && (
            <button type="button" className="linklike" onClick={() => setOpen(true)}>
              Set it up now
            </button>
          )}
        </li>
        <li>
          <a href={href({ page: "settings", section: "who-sees" })}>Who sees your lookups</a>
        </li>
      </ul>
      {open && !evmReady && (
        <div id="ready-setup" className="ready-setup" ref={setup}>
          <KeySetup which="alchemy" />
        </div>
      )}
    </section>
  );
}

const RECENT_KIND: Record<RecentKind, string> = {
  address: "Address",
  transaction: "Transaction",
  trace: "Trace",
  "saved trace": "Saved trace",
};

/** What was opened lately, to pick instead of pasting again (this computer only). */
function RecentSection() {
  const recent = useRecent();
  if (recent.length === 0) return null;
  return (
    <section style={{ display: "grid", gap: 10 }} aria-labelledby="recent-head">
      <div className="panel-head" style={{ marginBottom: 0 }}>
        <h2 id="recent-head">Recently opened</h2>
        <button type="button" className="btn subtle" onClick={clearRecent}>
          Clear list
        </button>
      </div>
      <ul className="recent-list">
        {recent.map((r) => (
          <li key={r.href}>
            <span className="muted small">
              {RECENT_KIND[r.kind]}
              {r.chain ? `, ${CHAIN_NAMES[r.chain]}` : ""}
            </span>
            <a href={r.href} className={r.kind === "address" || r.kind === "transaction" ? "mono" : undefined}>
              {r.kind === "address" || r.kind === "transaction" ? shortId(r.label, 12, 10) : r.label}
            </a>
            <span className="muted small">{formatAgo(r.at)}</span>
          </li>
        ))}
      </ul>
      <p className="muted small">Kept in this window on this computer only. Traces reopen with their settings filled in.</p>
    </section>
  );
}

/** The start page. Its big box is the page's one search (the top bar has none here): the
 * look-up's error is said under it, not at the top of the page. */
export function Home({
  onLookup,
  lookupError = null,
  onRetry,
  unknownLink = false,
  looking = null,
  onStop = () => {},
}: {
  unknownLink?: boolean;
  onLookup?: (query: string, own: boolean) => void;
  lookupError?: unknown;
  /** Looks the same up again after `lookupError`. */
  onRetry?: () => void;
  /** What is being looked up now, from this page's box. */
  looking?: string | null;
  onStop?: () => void;
}) {
  const demos = useAccountDemos();
  const keys = useKeys();
  const evmLocked = keys !== null && !keys.alchemy_key_set;
  const cardId = useId();
  const labels = useLabelUpdates();
  const newer = labels.view?.newer_version ?? null;
  const age = ageText(CODE_DATE, new Date(), labelsComeApart(labels.view));
  /** The person ticked "This is my own payment": the looked-up page and its traces say "your". */
  const [own, setOwn] = useState(false);
  return (
    <div className="page">
      <div className="home">
        <div className="home-top">
          <header>
            {unknownLink && (
              <p className="muted" role="status">
                That link does not lead to a page of OpenChainTrail, so this is the start page. Paste the address or transaction below.
              </p>
            )}
            <h1>Where did the money go?</h1>
            <p className="lede">Paste a Bitcoin, Ethereum or Tron transaction or address.</p>
            {onLookup && (
              <Search hero onLookup={(q) => onLookup(q, own)} error={lookupError} onRetry={onRetry} looking={looking} onStop={onStop}>
                {/* Right under the box, its suggestions below it: they never cover it. */}
                <label className="check home-own" title="The answer then says “your payment”">
                  <input type="checkbox" checked={own} onChange={(e) => setOwn(e.target.checked)} />
                  <span>This is my own payment</span>
                </label>
              </Search>
            )}
            {keys && <Readiness keys={keys} />}
          </header>
          <RouteArt />
        </div>

        <WatchedList />

        <LabelLine labels={labels} />

        <div className="home-more">
          <ScamStart />
          <section aria-labelledby={`${cardId}-several`}>
            <h2 id={`${cardId}-several`}>Several wallets?</h2>
            <p>Paste 2 to 20 addresses and see if they are connected.</p>
            <p>
              <a href={href({ page: "connect" })}>Compare wallets</a>
            </p>
          </section>
          <section aria-labelledby={`${cardId}-real`}>
            <h2 id={`${cardId}-real`}>Try a real case</h2>
            <div className="examples">
              {EXAMPLES.filter((e) => !isMock || e.demo).map((e, i) => (
                <Example
                  key={e.title}
                  id={`${cardId}-ex${i}`}
                  title={e.title}
                  when={e.when}
                  text={e.text}
                  to={e.route}
                  note={e.needsKey && evmLocked ? "Needs the free Alchemy key: the trace asks for it when it starts." : null}
                />
              ))}
            </div>
            {isMock && EXAMPLES.some((e) => !e.demo) && (
              <p className="muted small">Not recorded in this demo: {EXAMPLES.filter((e) => !e.demo).map((e) => e.title).join("; ")}.</p>
            )}
          </section>
        </div>

        <RecentSection />

        {demos.length > 0 && (
          <section className="home-demos">
            <h2>Ethereum and Tron (made-up demo data)</h2>
            <p className="muted small">Invented transactions and labels, to show the pages. Not real cases.</p>
            <div className="examples">
              {demos.map((e, i) => (
                <Example key={e.title} id={`${cardId}-demo${i}`} title={e.title} text={e.text} to={e.route} />
              ))}
            </div>
          </section>
        )}

        {newer && <NewerVersion newer={newer} />}
        {!newer && age && (
          <p className="small update-newer" data-old-copy>
            {age} <a href={href({ page: "settings", section: "version" })}>Check for a newer version</a>
          </p>
        )}

        <div className="home-legal muted small">
          <p>
            Free and open source, provided as is (Apache License 2.0). A label is a lead, not proof. Not legal,
            financial or investigative advice.
          </p>
          <details className="fold">
            <summary>More about data, labels and limits</summary>
            <p>
              Free and open source, provided as is, without warranty of any kind (Apache License 2.0). It reads public
              blockchain data through the services named in Settings, which can see the addresses and transactions you
              look up; the project itself collects nothing. A label says who an address is thought to belong to and how sure that is, not proof
              of who controls an address or that anyone did wrong; names of exchanges and other services are used only
              to identify them. Nothing here is legal, financial or investigative advice: verify every lead before you
              act on it.
            </p>
          </details>
        </div>
      </div>
    </div>
  );
}

/** A documented case or a demo: one link, its name, with its chain and year beside it. What happened is
 * its description, for the pointer and for a screen reader. */
function Example({ id, title, when, text, to, note }: { id: string; title: string; when?: string; text: string; to: Route; note?: string | null }) {
  return (
    <div className="example">
      <a className="example-link" href={href(to)} title={text} aria-describedby={note ? `${id} ${id}-key` : id}>
        {title}
      </a>
      {when && <span className="muted small">{when}</span>}
      <span id={id} className="sr-only">
        {text}
      </span>
      {note && (
        <span id={`${id}-key`} className="small example-note">
          {note}
        </span>
      )}
    </div>
  );
}

/** What the app does, as a drawing: a payment, the way it went, the exchange it reached. */
function RouteArt() {
  return (
    <svg className="home-art" viewBox="0 0 410 280" aria-hidden="true" focusable="false">
      <g fill="none" strokeWidth="5" stroke="var(--rule)">
        <path d="M150 74H284Q314 74 314 52T340 24H378" />
        <path d="M166 150V218Q166 254 138 254H100" />
      </g>
      <path d="M26 74H140Q166 74 166 104V136Q166 164 196 164H280Q308 164 308 194V206Q308 234 338 234H378" fill="none" strokeWidth="6" stroke="var(--route)" />
      <circle cx="378" cy="24" r="12" fill="var(--n-unexplored)" />
      <circle cx="96" cy="254" r="12" fill="var(--n-unexplored)" />
      <circle cx="26" cy="74" r="22" fill="var(--trail)" />
      <circle cx="166" cy="104" r="13" fill="var(--surface)" stroke="var(--route)" strokeWidth="6" />
      <circle cx="236" cy="164" r="13" fill="var(--surface)" stroke="var(--route)" strokeWidth="6" />
      <circle cx="378" cy="234" r="28" fill="var(--n-exchange)" />
      <g fill="none" stroke="var(--surface)" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
        <path d="M366 230 378 222 390 230M368 236V244M378 236V244M388 236V244M365 249H391" />
      </g>
    </svg>
  );
}
