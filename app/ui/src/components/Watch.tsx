// Watched wallets (ADR-0199): the button on an address's page, and the line above every page when
// money has left one. The start page's list is `WatchedWallets.tsx`; the words are in `lib/watch.ts`.

import { Suspense, lazy } from "react";
import type { Chain } from "../api/types";
import { href } from "../lib/route";
import { isWatched, noticeText, sawMoves, stopWatching, useWatch, watchWallet } from "../lib/watch";
import { ErrorBox } from "./bits";

export const WHILE_OPEN = "Checked every 15 minutes while OpenChainTrail is open.";

const WatchedWallets = lazy(() => import("./WatchedWallets").then((m) => ({ default: m.WatchedWallets })));

/** The start page's list; nothing until a wallet is watched. */
export function WatchedList() {
  const { view, error } = useWatch();
  if (!view?.wallets.length) return error ? <ErrorBox error={error} /> : null;
  return (
    <Suspense>
      <WatchedWallets />
    </Suspense>
  );
}

export function WatchButton({ chain, address }: { chain: Chain; address: string }) {
  const { view, error } = useWatch();
  const on = isWatched(view, chain, address);
  return (
    <div className="watch-this">
      <button type="button" className="btn" disabled={!view && !error} onClick={() => void (on ? stopWatching(chain, address) : watchWallet(chain, address))}>
        {on ? "Stop watching" : "Watch this wallet"}
      </button>
      <span className="small muted" role="status">
        {on ? `You will be told when money leaves it. ${WHILE_OPEN}` : ""}
      </span>
      <ErrorBox error={error} />
    </div>
  );
}

/** Above every page until it is answered. The live region is always there, so that it is spoken. */
export function WatchNotice({ home }: { home: boolean }) {
  const { view } = useWatch();
  const text = noticeText(view);
  return (
    <div role="status">
      {text && (
        <div className="watch-notice">
          <span>{text}</span>
          {!home && <a href={href({ page: "home" })}>See it</a>}
          <button type="button" className="btn subtle" onClick={() => void sawMoves()}>
            OK
          </button>
        </div>
      )}
    </div>
  );
}
