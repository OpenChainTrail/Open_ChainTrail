# ADR-0164: What a payment was worth when it was made

Date: 2026-12-28 · Status: accepted

## Why
"63.69 BTC" or "1,400 TRX" says little to someone who lost money or reads a report about it. Outside readers asked for amounts in ordinary money. A price is not a
fact of the chain, though, and a wrong one, or one of another day, would mislead.

## Decision
1. **One price a trace:** that of the traced coin when the traced payment was made. It gives the worth of the payment (under the Story's headline, and in the
   payment's rows of every report and of the words to copy) and of the end the Story shows, said as "at the price when the traced payment was made". Never the worth on the
   day the money arrived somewhere. A trace of several payments has no one time and shows none.
2. **Sources:** those already asked (`docs/DATA_SOURCES.md`, Prices). A bitcoin's price is asked of mempool.space only where the trace itself was read from it: the page
   sends the hosts of the trace's own request list, `ct-service/src/worth.rs` asks no other. Only a time is sent. USDT and USDC count as a dollar, an assumption said wherever
   a worth is explained. Any other token has none.
3. **Digits:** three of a price of that hour or minute, "about"; two of one worked out between two weekly prices (bitcoin before March 2022) or two daily ones (to
   December 2022, and where an answer lacks a day's hours), "roughly", with the two days and "can be about 10% off" or "a few percent off" beside it, on screen, in the reports and in the words to copy.
4. **Apart from the trace:** asked once the result is on screen, given up after 25 seconds, any failure is "no price". No lead, share, sum, check or fact uses it; it is
   not in the evidence file. The one sentence that no price was found is under "More about this answer".
5. **Kept with a saved trace** (`view_state.worth`), read as untrusted: the same number, source and time when reopened, no request. An imported trace shows none.

## Measured
Against Bitstamp, Coinbase and Binance, December 2026: bitcoin since 2023 within 0.1% of the hour's price (15 times) and within 1% of the minute's (9 times); bitcoin from 2012 to 2022 half within 2%, the worst 10.4% off (51 times; four
more, between weeks over 20% apart, show nothing); between daily prices 99 of 100 within 3.8% (32,032 hours); ether and TRX within 0.4% (15 times). The Colonial Pipeline ransom reads "roughly $4.1 million"; at that hour's price it was 4.4.

## Limits
TRX has no value before about mid-2024: the pool its price is read from had too few trades (0 of 6 random times in 2023, 4 of 6 in 2024, 12 of 12 since). Ether has none before
May 2021. Bitcoin before March 2022 is rough. An exact old price needs one more host; not done, since it would learn of the lookup.

## Later, perhaps
A small table of daily bitcoin prices built into the program: exact enough for old payments and no host is told anything. It needs a source whose terms allow
shipping it.
