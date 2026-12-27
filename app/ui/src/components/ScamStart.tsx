// "Were you scammed? Start here" on the start page (ADR-0089): before, a victim saw
// court cases as the examples and nothing saying where a transaction id is found. A few plain
// lines, the rest in a fold: where the id is in a wallet's history and in an exchange's
// withdrawal record (drawn as generic panels, not any product's screens), what it looks like,
// and that the address paid works too.

import { RECOVERY_SCAM } from "../lib/nextSteps";

/** Simple drawings of where the id is: generic panels, not pictures of any wallet or exchange. */
function WherePicture({ kind }: { kind: "wallet" | "exchange" }) {
  return (
    <svg className="key-picture" viewBox="0 0 160 96" width="160" height="96" aria-hidden="true" focusable="false">
      <rect x="1" y="1" width="158" height="94" rx="8" className="kp-frame" />
      <rect x="1" y="1" width="158" height="16" rx="8" className="kp-bar" />
      {kind === "wallet" ? (
        <>
          <text x="10" y="12" className="kp-small">
            History
          </text>
          <text x="14" y="32" className="kp-text">
            Sent
          </text>
          <text x="146" y="32" className="kp-text" textAnchor="end">
            −2,000 USDT
          </text>
          <text x="14" y="48" className="kp-small kp-faint">
            Details
          </text>
          <text x="14" y="62" className="kp-small">
            Transaction ID (TxID, Hash)
          </text>
          <rect x="14" y="67" width="132" height="14" rx="3" className="kp-field" />
          <text x="18" y="77" className="kp-small kp-mono">
            4a7f19c2…e83b05d1
          </text>
          <rect x="120" y="69" width="22" height="10" rx="2" className="kp-button" />
          <text x="123" y="76.5" className="kp-small kp-on-button">
            Copy
          </text>
        </>
      ) : (
        <>
          <text x="10" y="12" className="kp-small">
            Withdrawals
          </text>
          <text x="14" y="32" className="kp-text">
            USDT · Completed
          </text>
          <text x="14" y="46" className="kp-small kp-faint">
            To  T…(the address you paid)
          </text>
          <text x="14" y="62" className="kp-small">
            TxID
          </text>
          <rect x="14" y="67" width="132" height="14" rx="3" className="kp-field" />
          <text x="18" y="77" className="kp-small kp-mono">
            9c03d7ab…51fe62
          </text>
          <path d="M120 74 h18 m-5 -4 l5 4 l-5 4" className="kp-arrow" />
        </>
      )}
    </svg>
  );
}

export function ScamStart() {
  return (
    <section className="scam-start" aria-labelledby="scam-head">
      <h2 id="scam-head">Were you scammed? Start here</h2>
      <ol className="scam-steps">
        <li>Find the transaction id of your payment: in your wallet's history, or your exchange's list of withdrawals.</li>
        <li>Paste it in the box above and press Look it up. Then press “Follow” at your payment, and OpenChainTrail follows the money.</li>
        <li>
          The answer says who to tell: the exchange the money reached, or where to report it when none is named yet. Copy the words it gives you, or save “Report to hand over” and use the file to
          report the theft, with your own records.
        </li>
      </ol>
      <p className="small">{RECOVERY_SCAM}</p>
      <details className="fold">
        <summary>Where the transaction id is, and what it looks like</summary>
        <ul className="key-steps-drawn scam-where">
          <li>
            <WherePicture kind="wallet" />
            <span>
              In a wallet app: open the payment in its history. The id is called Transaction ID, TxID or Hash; copy it, or copy
              the “View on explorer” link.
            </span>
          </li>
          <li>
            <WherePicture kind="exchange" />
            <span>In an exchange account: open your withdrawal or sent payment. The id is usually called TxID.</span>
          </li>
        </ul>
        <p className="small">
          It is a long run of letters and digits: 64 of them for Bitcoin and Tron, or 0x and 64 more for Ethereum. You do not need to
          know which chain: OpenChainTrail finds it. An explorer link works too.
        </p>
        <p className="small">
          No id? The address you paid works too: paste it to see what arrived there and where it went.
        </p>
      </details>
    </section>
  );
}
