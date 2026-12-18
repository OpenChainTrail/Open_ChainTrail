// What a trace asks the label index: the address with the chain it is on. Labels are kept per
// chain, and one hex address on a rollup can be another party's than on Ethereum; without the
// chain a `0x` address is looked up as Ethereum's.

import type { Chain } from "../api/types";

export function labelLookupRequest(address: string, chain: Chain): { address: string; chain: Chain } {
  return { address, chain };
}
