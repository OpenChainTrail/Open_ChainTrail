import type { OutputView } from "../api/types";
import { formatInt, shortId } from "../lib/format";
import { href } from "../lib/route";

/** Whether an output is spent, and where, as far as the source says: one it calls spent is never "at rest". */
export function SpentIn({ output: o }: { output: Pick<OutputView, "spent" | "spent_by" | "spent_height"> }) {
  if (!o.spent) return <span>Unspent: funds at rest</span>;
  if (!o.spent_by) return <span className="muted">Spent; the source did not say in which transaction</span>;
  return (
    <span className="muted">
      Spent in{" "}
      <a className="mono" href={href({ page: "tx", txid: o.spent_by })}>
        {shortId(o.spent_by)}
      </a>
      {o.spent_height ? ` (block ${formatInt(o.spent_height)})` : " (unconfirmed)"}
    </span>
  );
}
