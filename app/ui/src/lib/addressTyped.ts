// An address typed where a transaction id belongs: its page is offered beside the message, so that the
// person does not have to carry it to the search box themselves.

import type { AccountChain } from "../api/types";
import { looksLikeAccountAddress, looksLikeAddress } from "./format";
import { type Route, href } from "./route";

/** The link to the address's page, or null for any other text. A 0x address is on several chains: the
 * form's own (`chain`), else Ethereum. */
export function addressPage(text: string, chain?: AccountChain): string | null {
  const address = text.trim();
  if (looksLikeAddress(address)) return href({ page: "address", address });
  if (!looksLikeAccountAddress(address)) return null;
  const on: AccountChain = address.startsWith("T") ? "tron" : chain && chain !== "tron" ? chain : "ethereum";
  const to: Route = { page: "aaddress", chain: on, address };
  return href(to);
}
