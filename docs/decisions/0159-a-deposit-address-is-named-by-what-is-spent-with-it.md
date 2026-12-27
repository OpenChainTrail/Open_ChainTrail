# 0159: A deposit address is named by what is spent with it

**Status:** Proposed (2026-12-27); it changes what a trace says, so it waits for the owner's yes. Adds to point 1 of
[0045](0045-bitcoin-deposit-forwarding.md); uses the rule of [0140](0140-an-address-spent-with-a-services-address-is-in-its-wallet.md) and the test of [0137](0137-wallets-named-by-how-they-work.md), point 7.

## Context
A Bitcoin trace stops at an address that behaves like an exchange's deposit address. It named the exchange only where every payment
out went to one and the same labelled address. 25 deposit addresses that exchanges' own records confirm were traced to
([0154](0154-names-are-measured-over-whole-traces.md)): seven of the 19 decided on Bitcoin ended as "Likely service: deposit address", without a name. On all seven,
labelled addresses of the right exchange were spent with the address again and again, and no other company's. Binance gathers into two wallets, so
no single one is paid every time. Had the trace gone one step further, the rule of 0140 would have named it from one such address.

## Decision
1. **Three places are asked, in this order**, and the first that gives a label names the end (TRACING.md 3.3a):
   - one labelled address that every payment out paid (as before);
   - labelled addresses of one service, at least one in every payment out;
   - labelled addresses of one service **spent together with it**: each payment out is asked by the rule of 0140. At least half of them
     must give a name, all the same one, from at least three different addresses in all.
2. **Two names mean none.** Where labels name two services, in the wallets paid or beside the address, the third place or nothing decides.
3. **Never surer than before**: Medium at most, never above the label, and what named it is in the evidence.
4. Whether the address *is* a deposit address is decided as before. Only its name changes, so no trace goes further or stops earlier.

The thresholds were set before the saved cases were run again with them.

## Measured
- **The sign itself**, on 83 days it was not chosen on (0137, test 46: spent in one transaction together with three or more other addresses of the
  exchange and of no other): 777 right, none wrong, and silent on all 108 wallets of other services that pay into an exchange. The rule here asks
  for the three over all payments on the page, which is a little less, and for half of the payments, which is more.
- **The names test**, every Bitcoin case whose reading is in the repository or was read here: five more right names (Coinbase, Paxful twice, MEXC twice), no
  wrong one, no name lost, and no name at a person's own wallet.
- The four at Binance stay unnamed in that test only: the lists that name the addresses beside them rest in part on court papers, which the test
  switches off. In the app those lists are on.
- Readings too large for the repository were not run again; the page keeps what they gave before.

## Consequences
- The separate reference (`tests/reference_btc`) has the two new places, with four changed readings of them that its comparison must notice. As in 0045 it
  was written by the session that wrote the rule, so it checks the engine against the text, not the text.
- One owner who forwards payments and also spends an address wrongly labelled as an exchange's would get that name. Three addresses, half of the payments
  and one name throughout keep a single wrong label from doing it.
