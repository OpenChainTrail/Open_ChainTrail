// Under a "not found" on the trace pages (ADR-0089, `lib/otherChains.ts`): one button that looks
// the id up on the other chains its shape fits, saying first which hosts that tells, and opens
// the transaction's page on the chain that has it.

import { useState } from "react";
import { ApiError, call } from "../api/client";
import type { Chain } from "../api/types";
import { CHAIN_NAMES } from "../lib/assets";
import { areaOf, chainList, lookupHosts, otherChains } from "../lib/otherChains";
import { privacyAnchor } from "../lib/privacy";
import { go, href } from "../lib/route";

/** Whether an error is "not found" (the id is not on the chain asked). */
export function isNotFound(e: unknown): boolean {
  return (e instanceof ApiError || (!!e && typeof e === "object" && "kind" in e)) && (e as { kind: unknown }).kind === "not_found";
}

export function OtherChains({ id, chain }: { id: string; chain: Chain }) {
  const chains = otherChains(id, chain);
  const [state, setState] = useState<{ kind: "idle" } | { kind: "asking"; at: Chain } | { kind: "none"; failed: string[] }>({ kind: "idle" });
  if (chains.length === 0) return null;
  const hosts = lookupHosts(chains);
  const look = async () => {
    const failed: string[] = [];
    for (const c of chains) {
      setState({ kind: "asking", at: c });
      try {
        if (c === "bitcoin") {
          await call("btc_tx", { txid: id.trim().toLowerCase() });
          return go({ page: "tx", txid: id.trim().toLowerCase() });
        }
        await call("account_tx", { chain: c, hash: id.trim() });
        return go({ page: "atx", chain: c, hash: id.trim() });
      } catch (e) {
        // Not there: the next chain. Another failure (no key, a source down) is said.
        if (!isNotFound(e)) failed.push(`${CHAIN_NAMES[c]} could not be asked (${e instanceof Error ? e.message : String(e)})`);
      }
    }
    setState({ kind: "none", failed });
  };
  return (
    <div className="other-chains" role="group" aria-label="Look on the other chains">
      <p>
        <strong>The id may be right and the chain wrong.</strong> Transaction ids on {chainList([chain, ...chains])} look alike.
      </p>
      <button type="button" className="btn primary" onClick={() => void look()} disabled={state.kind === "asking"}>
        {state.kind === "asking" ? `Looking on ${CHAIN_NAMES[state.at]}…` : `Look it up on ${chainList(chains)}`}
      </button>
      <p className="small muted">
        This tells the data services of {chainList(chains)} about the id. Where one has it, its transaction page opens.
      </p>
      <details className="fold small">
        <summary>Which services</summary>
        <p className="muted">
          {hosts.join(", ")}. <a href={href({ page: "settings", section: privacyAnchor(areaOf(chains[0]!)) })}>Who sees your lookups</a>
        </p>
      </details>
      {state.kind === "none" && (
        <p className="small" role="status">
          {state.failed.length > 0 ? `${state.failed.join("; ")}. ` : ""}
          Not found on {chainList(chains)} either: check the id for a typo, or copy it again from your wallet's or exchange's history.
        </p>
      )}
    </div>
  );
}
