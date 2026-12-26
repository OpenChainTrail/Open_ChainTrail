// The freeze route (ADR-0084, `lib/freezeRoute.ts`): a token its issuer can freeze still at an
// address, said in one line with what to do. On the address page from what that page read; in the
// Story for the address the traced payment went to, read once while the app runs.

import { useContext, useEffect, useState } from "react";
import type { AccountChain, AccountHoldingsView } from "../api/types";
import { knownToken } from "../lib/assets";
import { shortId } from "../lib/format";
import { FREEZE_CAVEAT } from "../lib/freezes";
import { alreadyRead, readAddress } from "../lib/freezeRead";
import { freezable, freezeRouteLine, heldNow } from "../lib/freezeRoute";
import type { Trace } from "../lib/model";
import { SavedTraceContext } from "./CaseMemory";
import { Term } from "./Term";

/** The lines for one address, from its page's tokens and freeze lists; nothing when it holds no
 * freezable official token. */
export function FreezeRouteNote({ chain, view, who }: { chain: AccountChain; view: Pick<AccountHoldingsView, "tokens" | "freezes">; who: string }) {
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
          The issuer of an official token can stop an address from sending it in the token's contract. It does so on an
          official request or a court order, not when a person asks. {FREEZE_CAVEAT} The balance and the <Term id="freeze-list">freeze list</Term> are read now,
          and either can change at any time.
        </p>
      </details>
    </div>
  );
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
  const [view, setView] = useState<AccountHoldingsView | null>(null);
  // A trace from an imported case file nobody has checked here: the address is the file's, so it is read
  // only when the person asks, never because the file was opened.
  const imported = useContext(SavedTraceContext)?.imported === true;
  const [asked, setAsked] = useState(false);
  const waits = imported && !asked && !(chain && address && alreadyRead(chain, address));
  useEffect(() => {
    let live = true;
    setView(null);
    if (chain && address && !waits) void readAddress(chain, address).then((v) => live && setView(v));
    return () => {
      live = false;
    };
  }, [chain, address, waits]);
  // An answer for another address never shows: the effect drops a read it no longer waits for.
  if (!chain || !address) return null;
  if (waits)
    return (
      <div className="freeze-route" role="note">
        <p className="small">
          The issuer of {t.seedAsset.symbol} can freeze it. This trace came in a case file, so the address paid has not been looked up here.{" "}
          <button type="button" className="linklike small" data-freeze-ask onClick={() => setAsked(true)}>
            Check what it holds now
          </button>
        </p>
      </div>
    );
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
