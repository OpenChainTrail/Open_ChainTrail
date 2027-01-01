import type { Block } from "./report";

/** Said in a records request beside the address one step before a service's wallet. */
export const PAID_FROM_NOTE = "Paid from this address\nPossibly the deposit address for the row above";

/** A records request on a page: each row an entry of its own, so that an address and a transaction are never broken over
 * lines. The address that paid a service stands in that service's entry. */
export function requestEntries(rows: readonly string[][]): Extract<Block, { kind: "place" }>[] {
  const out: Extract<Block, { kind: "place" }>[] = [];
  for (const [who = "", address = "", tx = "", time = "", amount = ""] of rows) {
    const [txid = "", ...several] = tx.split("\n");
    const before = out[out.length - 1];
    if (who === PAID_FROM_NOTE && before) {
      before.lines.push({ label: "Paid from", text: `${address} (possibly the deposit address)` }, { label: "By transaction", text: [txid, ...several].join(" ") });
      continue;
    }
    const [title = "", ...known] = who.split("\n");
    const [figure = "", ...rest] = amount.split("\n");
    // What the name has in its brackets already is not said again.
    const said = known.filter((k) => !title.toLowerCase().includes(`(${k.toLowerCase()})`));
    out.push({
      kind: "place",
      n: String(out.length + 1),
      title,
      figure: figure.replace(/ \(on-chain\)$/, ""),
      address: address || null,
      meta: [...said, time === "" ? "" : time === "not known" ? "time not known" : time].filter(Boolean).join(" · "),
      lines: [...(txid ? [{ label: "Transaction", text: [txid, ...several].join(" ") }] : []), ...(rest.length > 0 ? [{ label: "Amount", text: rest.join(" ").replace(/ \(on-chain\)/g, "") }] : [])],
    });
  }
  return out;
}
