// The start page's list of watched wallets (ADR-0199), loaded once there is one.

import type { Chain, WatchedView } from "../api/types";
import { CHAIN_NAMES } from "../lib/assets";
import { formatUtc, shortId } from "../lib/format";
import { formatAgo } from "../lib/recent";
import { type Route, href } from "../lib/route";
import { checkWatched, followRoute, moveText, stopWatching, useWatch, watchedText } from "../lib/watch";
import { ErrorBox, Meter } from "./bits";
import { WHILE_OPEN } from "./Watch";

const page = (chain: Chain, address: string): Route => (chain === "bitcoin" ? { page: "address", address } : { page: "aaddress", chain, address });

function Wallet({ w }: { w: WatchedView }) {
  return (
    <li className={w.new > 0 ? "watched moved" : "watched"}>
      <div className="watched-head">
        <a href={href(page(w.chain, w.address))} className={w.label ? undefined : "mono"} title={w.address}>
          {w.label?.entity ?? shortId(w.address, 12, 10)}
        </a>
        <span className="muted small">{CHAIN_NAMES[w.chain]}</span>
        <button type="button" className="btn subtle" aria-label={`Stop watching ${shortId(w.address)}`} onClick={() => void stopWatching(w.chain, w.address)}>
          Stop watching
        </button>
      </div>
      <p className={w.moved > 0 ? "watched-moved" : "small"}>{watchedText(w)}</p>
      {w.moves.length > 0 && (
        <ul className="watched-moves">
          {w.moves.slice(0, 3).map((m) => (
            <li key={`${m.tx_hash}-${m.to}-${m.asset.contract}`}>
              <span>{moveText(m)}</span>
              {m.to_label && <Meter confidence={m.to_label.confidence} />}
              <span className="muted small" title={formatUtc(m.time)}>
                {formatAgo(m.time * 1000)}
              </span>
              <a href={href(followRoute(w.chain, m))}>Follow it</a>
            </li>
          ))}
        </ul>
      )}
      {w.problem && (
        <p className="small watched-caution">
          Not checked{w.checked ? ` since ${formatAgo(w.checked * 1000)}` : ""}: {w.problem}
        </p>
      )}
    </li>
  );
}

export function WatchedWallets() {
  const { view, checking, error } = useWatch();
  if (!view?.wallets.length) return null;
  return (
    <section style={{ display: "grid", gap: 10 }} aria-labelledby="watched-head">
      <div className="panel-head" style={{ marginBottom: 0 }}>
        <h2 id="watched-head">Wallets you watch</h2>
        <button type="button" className="btn subtle" disabled={checking} onClick={() => void checkWatched(true)}>
          {checking ? "Checking…" : "Check now"}
        </button>
      </div>
      <ul className="watched-list">
        {view.wallets.map((w) => (
          <Wallet key={`${w.chain}-${w.address}`} w={w} />
        ))}
      </ul>
      <ErrorBox error={error} />
      <p className="muted small">{WHILE_OPEN}</p>
    </section>
  );
}
