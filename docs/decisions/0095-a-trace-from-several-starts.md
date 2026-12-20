# 0095: A trace from several starts: one trace, one accounting

**Status:** Accepted (2026-12-20)

## Context
A trace started from one thing: one Bitcoin output, the payment to one address in one transaction, or one
whole transaction; on account chains, what one transaction paid one address. Two kinds of work did not fit.

- **A case with several payments.** Ransomware and theft cases have many: three ransom wallets paid by
  hundreds of victims, a bridge drained in several withdrawals. Each payment needed a trace of its own,
  joined by hand on the board ("Follow from here", ADR-0074). Each of those traces sees the others'
  money as other funds: a wallet that received two of the payments and sent all of it on is "mixed" in
  both, and its amounts are shares, where together they are simply the traced funds.
- **A lead made of several transfers.** A source that paid the traced address seven times is one lead;
  "Trace further back" from it took the largest transfer and said "1 of 7 transfers" (ADR-0088 part C),
  because the engine took one seed.

Adding up single traces after the fact is not sound. Their thresholds and budgets differ, and above all
they can overlap: where one start's money was paid on in a payment that is itself another start (the
first ransom wallet forwarding to the second), a sum counts that money twice with nothing in either
trace to say so.

## Decision
1. **Several starts go into the engine.** One trace, one queue, one budget, one accounting.
   - Bitcoin: `Seed::Several { starts }`, 2 to 200 starts (`MAX_STARTS`), each one output or the payment
     to one address, of one transaction or of many; forward only. Every seed output is a coin at hop 0;
     the traced amount is their sum; the start addresses are all of theirs.
   - Account chains: `AccountSeed::more`, up to 199 more starts beside the first, each a transaction
     and a recipient, all in the trace's one asset; forward and backward. Every start's seed transfers
     are traced as rule 1 traces one start's; forward every recipient is a seed address.
   - A follow-up continues an earlier trace, and on account chains its transfers are often traced only
     in part (their share under the allocation rule) and already mixed. So each account start carries
     its own share to follow and mixing point (`AccountStart::share`, `mixed_in`; the first start's are
     the settings', as before). Bitcoin's several starts are whole outputs: a Bitcoin lead is one
     output, so no follow-up needs more.
   - Refused, in plain words: the same output or the same transaction and recipient named twice, a
     whole Bitcoin transaction as one of several starts, a Bitcoin continuation with several starts,
     several Bitcoin starts backward (the backward rules join branches per transaction and were left as
     they are), a start whose transaction paid the address nothing in the asset.
2. **Money that reaches another start is counted once.** A traced part that arrives at a seed output
   (Bitcoin) or in a seed transfer (account chains: the same transfer by the tests the engine already
   uses) is not added to it: that start is traced in full from where it begins. (Where an account
   start is a continuation that follows only a share of its transfer, the part first fills what the
   transfer has left, joining as a transfer reached again does; only what is beyond the transfer's
   amount is counted already.) The part ends there in a
   lead of kind `unexplored` with the new stop reason `at_start`, titled "Not followed twice: this is a
   start of the trace, followed from there", one per seed output or seed transfer. The flow into it is
   still drawn. So leads + fees + small branches still equal the traced amount, every real end holds
   money once, and the sum of the `at_start` leads is exactly what the starts count twice. The app says
   that sum beside the answer and takes it out of the amount shares are of.
   - Why a lead and not a smaller traced amount: which start's money reaches which is only known once
     the trace has run, and the traced amount decides the default minimum branch before it starts.
   - Why not let it join (as the same transfer reached twice joins in a trace from one start, keeping
     its amount and adding the seed equivalent): every end past that point would carry a seed
     equivalent larger than its amount with nothing swapped, and on Bitcoin a coin cannot carry more
     than its value at all.
   - A trace from one start is unchanged, the Tron case where funds come back through the seed transfer
     included (§4, "Same transfer, two sources"): the new rule applies only with several starts.
3. **The report.** Bitcoin's `seed_outputs` already lists outputs with their transactions; `seed` reads
   "*N* starts: …". An account report gains `starts` (every start: transaction, first sender, recipient,
   time, amount), written only for several, and its single seed fields are the first start's, so a
   report from one start is byte for byte what it was and older readers of it are unaffected. The
   graphs mark every start (Bitcoin: one start point per seed transaction).
4. **Exact rules.** TRACING.md's "Exact rules for a Bitcoin trace" (the start, order of work) and §4.5
   rule 1a state the above precisely enough to recompute a report; the blind reference implementations
   are extended from that text alone and compared with the engine on generated cases with several
   starts, overlapping ones included.
5. **In the app.**
   - A follow-up from a lead or point made of several transfers traces all of them: "Trace further
     back (all 7 transfers)", "Trace onward (all 3 transfers)". "1 of N" (ADR-0088 part C) remains
     only where the transfers number more than the most starts a trace takes.
   - On an address page, payments can be ticked and traced together ("Trace these payments
     together"); the trace form takes more starts ("Add another payment").
   - The command line: `--also <txid:vout | txid=address>` (Bitcoin) and `--also <hash=address>`
     (account chains), repeated.
   - The Story's first line says how many starts and their sum; where starts overlap it says how much is
     counted twice and what the distinct amount is.

## Consequences
- A saved case holding a trace from several starts cannot be opened by an earlier version (it does not
  know the seed or the stop reason); traces from one start are written as before.
- "Verify facts" needs nothing new: it checks every recorded fact whatever the seed, and makes the
  result again from the recording with the same seed (ADR-0088 part B).
- The short-trace sets and the measured error rates are of traces from one start and are unchanged.
  Several starts are covered by the engine's tests and the reference comparison, not by a sampled set:
  open in the ROADMAP.
- Not done: several starts in different assets (one accounting needs one unit), several Bitcoin starts
  backward, starts chosen by a date range typed in (the address page's ticks cover it by hand).
