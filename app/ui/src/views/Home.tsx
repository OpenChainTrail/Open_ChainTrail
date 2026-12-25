import { CODE_DATE, ageText } from "../lib/updateCheck";
import { useEffect, useId, useRef, useState } from "react";
import { call, isMock } from "../api/client";
import type { AccountTxView, SettingsView } from "../api/types";
import { KeySetup } from "../components/KeySetup";
import { LabelLine, useLabelUpdates } from "../components/LabelUpdate";
import { NewerVersion } from "../components/UpdateCheck";
import { ScamStart } from "../components/ScamStart";
import { Search } from "../components/Search";
import { isEvm } from "../lib/assets";
import { onKeysChanged } from "../lib/keys";
import { labelsComeApart } from "../lib/labelUpdate";
import { type PrivacyArea, privacyAnchor, whoSeesName } from "../lib/privacy";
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
    title: "Colonial Pipeline ransom, May 2021",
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
    title: "Silk Road “Individual X”, seized November 2020",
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
    title: "Lazarus Group exchange hack, July 2018",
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
const ACCOUNT_EXAMPLES: { title: string; text: string; params: AccountTraceParams }[] = [
  {
    title: "Exchange 10 hack, September 2019 (Ethereum USDT)",
    text: "Follow 194,591 stolen USDT through Defendant Properties 170 and 171 to an exchange's busy wallet (forfeiture complaint 1:20-cv-02396, ¶¶ 50, 59).",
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
    title: "al-Qassam Brigades donations, April 2025 (Tron USDT)",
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
    title: "USDT seized by the SDNY, 2025 (Tron, traced back)",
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

const EXAMPLES: { title: string; text: string; route: Route; needsKey?: boolean; demo: boolean }[] = [
  ...BTC_EXAMPLES.map((e) => ({
    title: e.title,
    text: e.text,
    route: { page: "trace", params: e.params } as Route,
    demo: DEMO_RECORDED.has(e.params.txid),
  })),
  ...ACCOUNT_EXAMPLES.map((e) => ({
    title: e.title,
    text: e.text,
    demo: DEMO_RECORDED.has(e.params.hash),
    route: { page: "atrace", chain: e.params.chain, params: e.params } as Route,
    needsKey: isEvm(e.params.chain),
  })),
];

/** The saved keys (never the keys themselves), read again whenever one is saved. */
function useKeys(): SettingsView | null {
  const [s, setS] = useState<SettingsView | null>(null);
  useEffect(() => {
    const read = () => call("settings_get", {}).then(setS, () => setS(null));
    void read();
    return onKeysChanged(() => void read());
  }, []);
  return s;
}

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
          <WhoSeesLink area="bitcoin" />
        </li>
        <li
          className="readiness-ready"
          title={keys.trongrid_key_set ? "No key needed." : "No key needed. A free TronGrid key (in Settings) makes long traces faster."}
        >
          <strong>Tron</strong>
          <span className="readiness-state">Ready</span>
          <WhoSeesLink area="tron" />
        </li>
        <li
          className={evmReady ? "readiness-ready" : "readiness-needs"}
          title={evmReady ? "Read with your Alchemy key." : "A free Alchemy key, a few minutes to get. No card needed."}
        >
          <strong>Ethereum, Arbitrum, OP Mainnet, Base</strong>
          <span className="readiness-state">{evmReady ? "Ready" : "Needs one free key"}</span>
          {!evmReady && !open && (
            <button type="button" className="btn small" onClick={() => setOpen(true)}>
              Set it up now
            </button>
          )}
          <WhoSeesLink area="ethereum" />
        </li>
      </ul>
      {open && !evmReady && (
        <div id="ready-setup" className="ready-setup" ref={setup}>
          <KeySetup which="alchemy" />
        </div>
      )}
      {evmReady && !keys.infura_key_set && (
        <p className="muted small">
          To check Ethereum facts against a second source, Verify facts asks for a free Infura key the first time you use it.
        </p>
      )}
    </section>
  );
}

/** Each chain's line in Settings' "Who sees your lookups". */
function WhoSeesLink({ area }: { area: PrivacyArea }) {
  return (
    <a
      className="readiness-who"
      href={href({ page: "settings", section: privacyAnchor(area) })}
      aria-label={whoSeesName(area)}
      title="Who sees these lookups"
    >
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
        <path d="M1.5 8 C3.5 4 12.5 4 14.5 8 C12.5 12 3.5 12 1.5 8 Z" fill="none" stroke="currentColor" strokeWidth="1.4" />
        <circle cx="8" cy="8" r="2.2" fill="currentColor" />
      </svg>
    </a>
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
export function Home({ onLookup, lookupError = null, unknownLink = false }: { unknownLink?: boolean; onLookup?: (query: string, own: boolean) => void; lookupError?: unknown }) {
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
        <header style={{ display: "grid", gap: 14 }}>
          {unknownLink && (
            <p className="muted" role="status">
              That link does not lead to a page of ChainTrail, so this is the start page. Paste the address or transaction below.
            </p>
          )}
          <h1>Where did the money go?</h1>
          <p className="lede">
            Paste a Bitcoin, Ethereum or Tron transaction or address. ChainTrail follows the money and shows how sure it
            is of each step. {/* A sentence, not a card: a card pushed the documented cases off the first screen. */}
            <a href={href({ page: "connect" })}>Several wallets? See if they are connected</a>
          </p>
          {onLookup && (
            // Right above the box, the stop before it by keyboard: under it the list of
            // suggestions covered it as soon as an id was typed.
            // The Story offers the same beside its answer.
            <label className="check home-own">
              <input type="checkbox" checked={own} onChange={(e) => setOwn(e.target.checked)} />
              <span>This is my own payment (the answer then says “your payment”)</span>
            </label>
          )}
          {onLookup && <Search hero onLookup={(q) => onLookup(q, own)} error={lookupError} />}
        </header>

        {keys && <Readiness keys={keys} />}

        <LabelLine labels={labels} />

        <ScamStart />

        <RecentSection />

        <section style={{ display: "grid", gap: 10 }}>
          <h2>Or try a documented case</h2>
          <div className="examples">
            {EXAMPLES.filter((e) => !isMock || e.demo).map((e, i) => (
              <ExampleCard
                key={e.title}
                id={`${cardId}-ex${i}`}
                title={e.title}
                text={e.text}
                to={e.route}
                action="Run trace"
                short
                note={e.needsKey && evmLocked ? "Needs the free Alchemy key: the trace asks for it when it starts." : null}
              />
            ))}
          </div>
          {isMock && EXAMPLES.some((e) => !e.demo) && (
            <p className="muted small">
              Not in this demo, which has no recording of them: {EXAMPLES.filter((e) => !e.demo).map((e) => e.title).join("; ")}.
              These examples run in the app itself.
            </p>
          )}
        </section>

        {demos.length > 0 && (
          <section style={{ display: "grid", gap: 10 }}>
            <h2>Ethereum and Tron (made-up demo data)</h2>
            <p className="muted small">
              These run the real trace engine on invented transactions and labels, to show the pages. They are not real
              cases.
            </p>
            <div className="examples">
              {demos.map((e, i) => (
                <ExampleCard key={e.title} id={`${cardId}-demo${i}`} title={e.title} text={e.text} to={e.route} action="Open" />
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
            Free and open source, provided as is (Apache License 2.0). A label is its source's claim, not proof. Not legal,
            financial or investigative advice.
          </p>
          <details className="fold">
            <summary>More about data, labels and limits</summary>
            <p>
              Free and open source, provided as is, without warranty of any kind (Apache License 2.0). It reads public
              blockchain data through the services named in Settings, which can see the addresses and transactions you
              look up; the project itself collects nothing. A label is an attribution by the source it names, not proof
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

/** A documented case or a demo: one link, its title, that takes the whole card (ADR-0085). The
 * link's name is exactly the words shown (WCAG 2.5.3); the sentences describe it, and what looks
 * like a button is a look, not a second control. */
function ExampleCard({ id, title, text, to, action, short, note }: { id: string; title: string; text: string; to: Route; action: string; short?: boolean; note?: string | null }) {
  return (
    <div className="example">
      <div className="example-words">
        <a className="example-link" href={href(to)} aria-describedby={note ? `${id} ${id}-key` : id}>
          {title}
        </a>
        <span id={id} className={`muted small${short ? " example-text" : ""}`} title={short ? text : undefined}>
          {text}
        </span>
        {note && (
          <span id={`${id}-key`} className="small example-note">
            {note}
          </span>
        )}
      </div>
      <span className="btn" aria-hidden="true">
        {action}
      </span>
    </div>
  );
}
