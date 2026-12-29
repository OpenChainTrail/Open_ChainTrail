# 0168: The most wanted unnamed wallets are looked up every week, and what is found is proposed

Date: 2026-12-28. Status: accepted by the owner (2026-12-28) as described here; switched off until they have seen it.

## Context

The weekly label refresh (ADR-0106) reads whole lists again. It does not ask about one wallet, so a source that answers
only by address, such as an explorer's name tag, is read before a release at most. Meanwhile the owner looked up the most
wanted wallets by hand. They asked for a job that does this by itself, from as many credible sources as possible, in every
region of the world.

## Decision

1. `.github/workflows/wallet-look-ups.yml` runs on Sundays after the label refresh, and
   `tools/look_up_wallets.py` does the work. The wallets come from `data/wanted-wallets.tsv`, in order, and nowhere else.
   Those a built-in label names by now are passed over.
2. **Fixed sources**, each approved by the owner: Tronscan's name tag (ADR-0101), WalletExplorer's wallet name (ADR-0063), the
   US court filings that print the address (ADR-0044), Blockscout's name
   tag (approved 2026-12-28, with a free key), and the open lists the label refresh reads, searched for what their import tools leave out. A new source needs the owner's yes, a sample measured against names already proved, and a line in
   `docs/LABEL_SOURCES.md`.
3. **It proposes, nothing more.** A name goes into the pack `weekly-look-ups`, on the branch `labels/look-ups`, in a draft
   pull request. Every name is read against its source before the pull request is merged. No workflow merges that branch.
4. **What a source says is read, never obeyed.** Its words are cut to one plain line. They become a label only where a table in
   this repository knows the service they name; any other name is a lead. A court filing, an open list and Blockscout
   give leads only: a document that prints an address does not say whose it is, and part of Blockscout's tags state no origin. Where two sources name two services, both are leads.
   A label is Medium at most, third party, with a caution.
5. **Leads** stand in the run's report, not in the pull request's files. The Sunday round reads them, and those that are
   unsure go to the owner.
6. **Limits:** each source has a most of requests a week and a pause between them (`--list`), one request at a time, and is left
   alone for the week after three failures in a row. Half of what a run may ask is always the top of the list; the other
   half moves on every week. More than 60 names at once stop the run. The run does not start beside the accuracy gate.
7. **Rights:** the job that reads the outside world can write nothing, and holds two keys, Tronscan's and Blockscout's, in one step. The job
   that opens the pull request holds no key and takes four files by name. Neither uses the account Claude signs in with.
8. **Off switch:** the repository variable `WALLET_LOOKUPS`. Only the value `on` lets it run; it is not set now.
9. **Taking a name out:** its group leaves the pack, and a line in `data/look-ups-left-out.tsv` keeps it from being
   proposed again.

10. **Sources whose terms forbid passing their content on are leads, never ignored** (the owner, 2026-12-28). The tool holds them
    apart (`held` in its `SOURCES`). The job on GitHub never asks them, because anyone can read its report; the Sunday round runs them by
    name and keeps what they say in the project's private files. A name goes in on evidence of our own, which the label
    states. A site that refuses programs is not read by one: a person opens it.

## The sources approved with it

| Source | Where | Confidence |
|---|---|---|
| FBI notice of 2026-10-31 on the theft from Binance, 627 addresses | `fbi-notices` | High, the notice's own words |
| CoinSwitch's six reserve posts, 259 | `ex-coinswitch` | Medium: some of what it lists is held with other companies |
| Hotcoin's Protection Fund, 9 | `ex-hotcoin` | High |
| Bybit's audit report, 2 its own list lacks | `service-published-wallets` | Medium |
| Israel's seizure orders, 799 | `israel-seizure-orders` | Low, category `forfeiture`: states no crime, never an end |
| Elliptic's list on the same theft, 42,772 | `elliptic-theft-list` | Low, category `hack`: never an end |
| Blockscout's name tags | leads of the weekly look-up | none until confirmed |

What a person reads of these labels says what the address is thought to be and how sure that is, never whose list it comes from (the
owner, 2026-12-28): "Named in a seizure order", "Possibly from the Binance theft of 2026-10-29". The source stays in the pack's own
record. An address that an exchange's list names keeps that name alone. Israel's orders are read again every week by the label refresh, Elliptic's list before a release.

The list is drawn from the study of the whole ledgers and from `docs/MOST_WANTED.md`, never from the half of the test
payments held out for `named_ends`, so that count stays an honest measure (ADR-0106).

## First run

2026-12-28, by hand from a work machine, 664 unnamed wallets on the list:

| Source | Looked up | Finds |
|---|---:|---|
| Tronscan's name tag | 130 | 3: Bibox, its name now in the tool's table; HiFiSwap, a lead; a warning mark |
| WalletExplorer's wallet name | 150 | none |
| The open lists | 664 | 9 wallets. Three (Bitcasino, Gamdom, Pluang) are built in through the tag pack's own table; the rest are leads |
| US court filings | 200 | 1 Bitcoin wallet, printed in filings of one civil case; a lead |
| Blockscout's name tag, in the test of the source, a longer list of Ethereum wallets | 626 | 30 wallets, all leads |

## Consequences

- A name that a source gives between two releases reaches the program within a week or two, instead of at the next release.

## Addendum of 2026-12-28: 188 more wallets on the list

The list grew from 664 to 852: accounts on Ethereum that 30 or more people paid in two days of a quarter, that took money since
December 2025 and that no label names. The two lists rank by different measures, so the new ones stand between the older
ones, one after every two, best first in each. Nothing else changed: the limits per run are the same, so the lower half is
seen a little less often.
