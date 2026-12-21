// The freeze route (ADR-0084, `lib/freezeRoute.ts`): a token its issuer can freeze still at an
// address, said in one line with what to do. On the address page from what that page read; in the
// Story for the address the traced payment went to, read once while the app runs.

import { useEffect, useState } from "react";
import { call } from "../api/client";
import type { AccountChain, AccountAddressView } from "../api/types";
import { knownToken } from "../lib/assets";
import { shortId } from "../lib/format";
import { FREEZE_CAVEAT } from "../lib/freezes";
import { freezable, freezeRouteLine, heldNow } from "../lib/freezeRoute";
import type { Trace } from "../lib/model";
import { Term } from "./Term";

/** The lines for one address, from its page's tokens and freeze lists; nothing when it holds no
 * freezable official token. */
export function FreezeRouteNote({ chain, view, who }: { chain: AccountChain; view: Pick<AccountAddressView, "tokens" | "freezes">; who: string }) {
  const held = heldNow(chain, view.tokens, view.freezes);
  if (held.length === 0) return null;
  return (
    <div className="freeze-route" role="note">
      {held.map((h) => (
        <p key={h.symbol} className={freezable(h) ? "callout" : "small"}>
          {freezeRouteLine(h, who)}
        </p>
      ))}
      <details className="fold">
        <summary>What a freeze does</summary>
        <p className="small muted">
          The issuer of an official token can stop an address from sending it in the token's contract. It does so on a request from the
          police or a court, not from a person. {FREEZE_CAVEAT} The balance and the <Term id="freeze-list">freeze list</Term> are read now,
          and either can change at any time.
        </p>
      </details>
    </div>
  );
}

/** Address pages read for the Story, by chain and address: one request each while the app runs. */
const read = new Map<string, Promise<AccountAddressView | null>>();

function readAddress(chain: AccountChain, address: string): Promise<AccountAddressView | null> {
  const key = `${chain} ${address}`;
  let p = read.get(key);
  if (!p) {
    p = call("account_address", { chain, address }).then(
      (v) => v,
      () => null,
    );
    read.set(key, p);
  }
  return p;
}

/** In the Story of a forward trace of a token its issuer can freeze: what the address the traced
 * payment went to holds now, and whether the issuer has frozen it. */
/** The address the Story's freeze route is read for: where a forward trace's payment of a token
 * its issuer can freeze went. Known from the trace alone, before anything is read, so the Story
 * can put the freeze route first and keep its place (ADR-0084 addendum). */
export function storyFreezeAddress(t: Trace): string | null {
  const chain = t.chain === "bitcoin" ? null : t.chain;
  const token = chain ? knownToken(chain, t.seedAsset.contract) : undefined;
  return t.direction === "forward" && token?.issuer ? (t.graph.nodes.find((n) => n.seed)?.address ?? null) : null;
}

export function StoryFreezeRoute({ trace: t }: { trace: Trace }) {
  const chain = t.chain === "bitcoin" ? null : t.chain;
  const address = storyFreezeAddress(t);
  const [view, setView] = useState<AccountAddressView | null>(null);
  useEffect(() => {
    let live = true;
    setView(null);
    if (chain && address) void readAddress(chain, address).then((v) => live && setView(v));
    return () => {
      live = false;
    };
  }, [chain, address]);
  // An answer for another address never shows: the effect drops a read it no longer waits for.
  if (!chain || !address) return null;
  // Its place is kept while the address is read, so the answer under it does not jump when the
  // line arrives. The line itself says nothing until then.
  if (!view)
    return (
      <div className="freeze-route freeze-route-wait" role="status">
        <p className="small muted">Reading what the address paid holds now…</p>
      </div>
    );
  return <FreezeRouteNote chain={chain} view={view} who={`The address ${t.starts.length > 1 ? "one of the traced payments" : "the traced payment"} went to (${shortId(address, 8, 6)})`} />;
}
