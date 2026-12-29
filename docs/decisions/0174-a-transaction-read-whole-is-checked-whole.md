# 0174: A transaction read whole is checked whole

Status: Accepted (2026-12-29)

## Context

An outside review of the fact checker's comparison of one Ethereum or Tron transaction (`check/compare.rs`) named three
places where something was not said. Each was tried with a test first:

1. **A move the trace's reading lacks.** A trace reads some transactions whole (`AccountTx`: "every value movement of
   the transaction"). A move the second source read and that reading lacked was reported only where it touched a history
   the trace had read. Between two other addresses, nothing said it, and the transaction counted as confirmed. Real.
2. **A movement without an address** (ADR-0039) of an owner whose history the trace did not read. Not a gap: only a
   history states these, a transaction read whole has no place for them, and the owner's history is asked where the
   trace read it. Pinned by a test, unchanged.
3. **A sender, fee or time the second source does not give.** The comparison was skipped and the transaction still
   counted as confirmed. Real, though rare: Infura's receipt gives no fee we work out for an operator fee or an
   Arbitrum system transaction, and our reader refuses the same ones; what is left is an answer with a field missing.

## Decision

- Every move above zero the source reads in a transaction the trace read whole must be in that reading, as often as the
  source reads it; one that is not is a wrong fact: "the trace's reading of it lacks …".
- Not asked: transactions known only from a history (known in part), internal transfers where the reading says its
  source lists none (`internal_unlisted`; an OP Stack deposit's mint is asked), and moves of a transaction whose result
  already differs.
- The readers leave out tokens whose number of decimals cannot be read. A move of a token the trace holds nowhere is
  therefore a note, which does not count against the check; of a token the trace holds elsewhere, it is wrong.
- A time, sender or fee the trace states and no agreeing source gives leaves the transaction "not verified", with the
  words "no other source gives its fee, so that is not checked". A sender and a fee are stated by a transaction read
  whole and by its payer's own history only.
- Tronscan's token list is read as our reader reads it: only rows of the type `Transfer`.

## Consequences

- Every stored recording that holds transactions read whole was asked again live on 2026-12-29: 112 transactions on
  Ethereum and the rollups against Infura, 54 on Tron against Tronscan. No finding of the
  new kinds; one transfer stayed "not verified" for a reason the check already had (a transfer by a contract, which Infura does not list).
- A trace that passed keeps passing unless its source left something out; the answers "wrong" and "not verified" can now
  appear where the check used to be silent.
