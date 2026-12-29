# 0152: A swap of several assets is shared out by worth, not by count

**Status:** Accepted (2026-12-26). Changes 0012's swap rule (TRACING.md §4.3, §4.5 rules 16 and 17; new rule 16a).

## Context
Where a swap paid back more than one transfer, each got the same share of the traced money, whatever it was. 100 tokens swapped for 1 ETH and
one base unit of another token: half of the money "went on" with the ether and half was "still held" in the speck. Every sum was right, the
written rule said so, and the second engine is written from that text, so no test could object. Going back through a swap had the same fault.
A contract can add such a token on purpose. Of the 21 different swaps in the recorded traces, one paid out two assets (a pool's two halves).

## Decision
1. **By worth where no price is needed.** Transfers of one asset by amount; the chain's coin and its wrapped form as one asset; USDT, USDC and
   DAI, known by contract and never by symbol, as a dollar each.
2. **What came back in the kind given is known.** 100 USDC swapped, 40 DAI and some ether back: the DAI is 40% and the ether the rest. Only
   where one asset was given. *Corrected 2026-12-29:* what the swap gave back of that same asset is taken off first. Of 100 USDT with 60 given
   back and 30 DAI beside some ether, the DAI is 30 of the 40 swapped, not of 100.
3. **A speck gets nothing:** less than a millionth of one whole unit. A unit would have to cost over a million dollars for that to be worth one.
   Where everything is a speck, nothing is left out.
4. **Otherwise equal, and said.** Assets whose worth beside each other is not known still share equally. That is right for a pool's two halves
   and a guess elsewhere, so the flow says "shared equally between 2 assets, whose worth beside each other is not known", and the Story,
   the Route table and the reports say it too.

## Not done
- **Prices.** The program can read an hour's price of ether and TRX (ADR-0134), but not a token's, and a price would have to be recorded and
  checked like any other fact of a trace. Ether beside dollars, with neither given, therefore stays an equal share.
- **A worthless token sent in quantity** still takes an equal share. No rule without a price can tell it from a pool's second half; the words
  beside the amount warn of it.
- A dollar token is counted as a dollar on the days it was not one.

## Consequences
- The addresses of the wrapped coins and dollar tokens are constants of the engine and stated in rule 16a; each was read from its contract
  (`symbol()`, `decimals()`) on 2026-12-26.
- A trace saved before keeps its result; "Verify facts" makes a saved result again from its facts and can now differ where a swap had several
  assets: it is told to be traced again, as after any change of a rule.
