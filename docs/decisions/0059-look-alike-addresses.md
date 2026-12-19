# 0059: Naming the look-alike address in an address-poisoning case

**Status:** Accepted (2026-12-18, the owner's "Ok that's good let's do it" to the third idea of the
research report on other open-source tracing tools).

## Context
In address poisoning a thief makes an address that begins and ends like one the victim pays,
gets it into the victim's history with a tiny payment or a worthless token, and waits for the
victim to copy the wrong line. ChainTrail already handled the amounts (dust cannot have replaced
the traced funds, TRACING.md §5) and flagged look-alike *tokens*, and its glossary explains the
trick, but nothing named the look-alike *address*. A victim who traces the payment that went
wrong saw an ordinary trace. Another open tool (Crypttrace) has a command for it.

The accuracy rule decides the shape. That two addresses share their first and last characters is
a fact. That one was made to deceive, or that a payment was a mistake, is not something the chain
states.

## Decision
1. **A pure check** in `ct_heuristics::lookalike` (TRACING.md §4.6): two different addresses of
   one form are look-alikes when they share at least their last 4 characters and, start and end
   together, at least 7 on Ethereum and the rollups (after `0x`) or 4 on Tron (after `T`)
   (`LOOKALIKE_MIN_END`, `LOOKALIKE_MIN_SHARED_EVM`, `LOOKALIKE_MIN_SHARED_TRON`). Among one
   wallet's movements the later-appearing one is reported against the wallet itself or the
   earliest-appearing address it looks like, with both first movements and the wallet's payments
   to the later one.
2. **Fact and inference kept apart.** The shared characters and the movements are facts. The
   reading "possibly address poisoning" is an inference, `address.lookalike`, fixed at Low. The
   UI words it "possibly" and never says the user "was tricked". It has a rule in
   `ct_trace::rules` and a glossary word.
3. **Display only.** No trace amount, lead, stop or label depends on it, and the trace report
   (`AccountTraceReport`) is unchanged, so the short-trace set, the blind reference
   implementations and the measured error rates are untouched.
4. **Two places.** The address page compares the movements it lists
   (`AccountAddressView::lookalikes`). An account trace that does not continue an earlier one
   checks the address it starts at against its payer's recent activity (two pages at most) and
   carries the answer beside the report (`AccountTraceView::lookalike`); the Story, the side
   panel and the reports show it.
5. **Its facts are checked like the trace's.** The transactions the answer names are read through
   the trace's recorder, so they sit in the evidence and "Verify facts" checks them against the
   second source. The search itself (the payer's activity pages) is not kept: only what is stated
   needs checking.
6. **Thresholds.** Wallets usually show the first 4 to 6 and the last 4 characters of an
   address. On Ethereum a copy good enough to pass there shares at least 7 in all; two unrelated
   addresses do that about once in 67 million pairs, so a chance pair among a few hundred
   counterparties is rare. Tron's were set on a real page (the affidavit address of the Hamas
   golden case): of eleven addresses that sent it dust within minutes of its two payments, the
   two best copies share 1 + 6 characters with the address just paid, one shares the last 4, six
   only the last 3. Four at the end agree by chance about once in 11 million pairs, three about
   once in 195,000, which a busy wallet's page reaches; so 4 is the floor and the six weakest
   baits on that page are not named. Where a chance pair does happen the fact is still true and
   the inference still says only "possibly".

## Consequences
- One more reader call per fresh account trace (the payer's activity, up to two pages, and at
  most two transactions), to the host that already serves the trace. The payer's address is now
  among the addresses that host sees; PRIVACY.md says so.
- Silence is not a finding: the UI shows nothing when no pair is found or a read failed, and no
  text may say "no look-alike found".
- Not covered: Bitcoin; look-alikes further along a trace; Tron baits that copy only three
  characters (most of the dust on the page above); baits that move nothing, which the
  Ethereum reader does not list. No error rate is measured for the inference: there is no public
  set of confirmed poisoning victims to measure against, which is one reason it stays at Low.
