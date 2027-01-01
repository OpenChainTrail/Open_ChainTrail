// Whose an account without a name likely is, a customer's deposit address or a company's own wallet, worked out from
// its payments while the page is open (ADR-0190, ADR-0197): the likely name and how sure, or that it is unknown.

import { call } from "../api/client";
import type { AccountChain } from "../api/types";
import { LabelList } from "../views/AddressView";
import { CategoryTag, Loading, Meter, useLoad } from "./bits";

/** The chains it was measured on: on the others nothing is asked. */
export const WHOSE_CHAINS: readonly AccountChain[] = ["ethereum", "arbitrum", "base", "tron"];

const IS = { deposit: "a customer's deposit address at", wallet: "a wallet of", address: "an address of" } as const;

export function Whose({ chain, address }: { chain: AccountChain; address: string }) {
  const { data, loading } = useLoad(() => call("account_whose", { chain, address }), [chain, address]);
  if (loading) return <Loading what="Working out who it likely belongs to…" />;
  // A read that failed is unknown too: the page's own reads say what went wrong.
  if (!data) return <LabelList labels={[]} address={address} />;
  const title = `${data.confidence === "low" ? "Possibly" : "Likely"} ${IS[data.kind]} ${data.entity}`;
  return (
    <div className="lead-meta" role="group" aria-label={title} style={{ color: "var(--ink)", fontSize: "var(--text-m)", padding: "8px 0" }}>
      <strong>{title}</strong>
      <CategoryTag category={data.category} />
      <Meter confidence={data.confidence} />
      <span className="basis inference">Inferred</span>
    </div>
  );
}
