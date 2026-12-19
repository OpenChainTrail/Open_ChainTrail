# 0048: A trace page a first-time user can act on

**Status:** Proposed (2026-12-13).

## Context
The independent review of 2026-12-13 (first-time user M3–M4, designer M1, M4 and m2,
investigator M4, report suggestions 2, 4 and 8) found that a victim reaching the end of a trace
was not told what to do next; that the trace form kept a third of the screen after a run (at
1024 px the graph had about 110 px); that the Standard level hid the graph that people coming
from other tools expect; that the start page had no search of its own; that the Ethereum key
setup was written for developers; and that backward traces did not name the address most of
the funds came through (the SDNY case: 9M of 12.5M USDT from one funder through one
pass-through, seen only in the flows table). ADR-0041 point 10 set the Standard level to the
Story and River tabs only (ADR-0043 added 3D); the owner's pick from the review overrides it.

## Decision
1. **What you can do now.** Every end of a trace, in the Story and in the lead details, gets a
   few plain sentences for a victim and the details to give (address, transaction, time,
   amount, an allocated amount said to be one), in one module, `lib/nextSteps.ts`, by kind of
   end: an exchange named by a label (its compliance or law-enforcement contact, the police
   with the report; the label a lead, not proof), an exchange found by behaviour (named as
   likely, with its confidence), another labelled service, a likely service no label names, a
   mixer, a bridge (where the trail goes on or stops), a contract, a listed (sanctioned or
   crime-linked) address, funds still held (a freeze may be possible; the existing freeze
   blocks), the trace's limits (continue from there), a stop for another reason, and an origin.
   Nothing there says more than the lead's claim.
2. **A busy collection wallet** (`service.busy_address`, `service.busy_wallet`) gets one
   sentence: which customer the funds belong to is only in the service's own records.
3. **Look one step past the sweep.** At a forward end found by behaviour and not named
   (`service.busy_*`, `service.deposit_address`, `account.deposit_address`,
   `service.tx_shape`), a button starts a short trace (two hops) through the existing
   "trace onward through this service" path, marked `look=sweep` in its link; that trace's
   Story opens with whether it reached an address labelled as an exchange, as a lead with the
   pooling caution, never as a fact. No new engine rule. Since 2026-12-19 (review 4: a first-time
   reader did not find it inside the folded advice) it is the Story's main button at such an end,
   with one line saying what it does; "Trace onward through this service" stays beside it.
4. **Backward summary.** A backward trace's short answer names the largest sources (its leads
   by seed share, at most three) and the addresses most of the funds passed through (an
   address that both received and sent traced funds, by the larger side, never above the
   seed; at least `PASS_THROUGH_MIN_PERCENT` of the traced amount; at most three).
5. **The form folds.** Once a trace is shown, the trace form becomes one line ("Forward from
   … · amount paid to … · chain") that opens the form again; a new run folds it again.
6. **Standard level.** The allocation rule (and its paragraph) shows at Standard only when a
   link set a rule other than pro-rata; a transaction's raw method id shows only at Advanced
   (Standard says "a contract call, not named" where no name is known).
7. **Amends ADR-0041 point 10:** the Standard level shows Story, River, 3D, **Graph and
   Route**; the Timeline and the view under the graph stay Advanced. The story's "see every
   transfer in the Route table" is offered at both levels.
8. **Start page search.** A large search field under "Where did the money go?", the same
   lookup as the header's.
9. **The Alchemy key setup** shows three drawn steps (simple panels drawn in the app, never
   pictures of the provider's site, which change and are not ours to copy), a line on cost
   (the free plan, no card) and on privacy (Alchemy sees the lookups; a link to "Who sees your
   lookups" in Settings), and only what Ethereum needs; the rollups and the endpoint address
   are a note under the steps. Infura is still asked for only by Verify facts.

## Consequences
- A new kind of end needs its words in `lib/nextSteps.ts`; the tests run every lead of the
  recorded traces through it and fail on a label not called a label.
- The board keeps one graph loaded at both levels, as before; only the tabs offered change.
- The e2e story checks expect five tabs at Standard.
