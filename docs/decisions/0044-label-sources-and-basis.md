# 0044: Label sources, second generation: who says so, and for which time

**Status:** Accepted (2026-12-13)

## Context
Version 0.4.0 ships 56,204 labels, but only 191 exchange addresses at 8 exchanges, all read in late
2022. The app's purpose is to trace funds to the exchange where they end, so this is its thinnest
part. The owner asked for the method that gives the most labels at the highest accuracy, kept
current, from sources that can be read directly: asking third parties for permission is a last
resort and is not part of this decision.

The research behind this record (two rounds, 2026-12-12 and 2026-12-13) looked at how commercial
tracing companies build their labels, and at every open source found. Its findings are kept in
`docs/LABEL_SOURCES.md`, the register of sources (used, candidate, blocked, rejected). In short:
companies start from addresses with a known owner (their own deposits and withdrawals at services,
official lists, the entities' publications, court records) and extend them with clustering rules.
The free and lawful part of that is larger than what ChainTrail used.

ADR-0008 stays in force (allowed sources, no scraping, confidence levels). This record adds to it.

## Decision

### 1. A label states its basis
A pack may state `basis`: who stands behind its labels.

| `basis` | Meaning | Worded as |
|---|---|---|
| `entity_published` | the entity lists the address as its own | "OKX lists this address as its own" |
| `official_act` | a government or a court names it | "An official list names this address as …" |
| `ledger` | read from the ledger without judgement | "Read from the ledger: …" |
| `research` | a published study or dataset attributes it | "Published research attributes …: a lead, not proof" |
| `third_party` | an analyst, a company or a community attributes it | "A third-party label …: a lead, not proof" |
| `user` | the user's own label | "You labelled this address as …" |
| `derived` | this project's own match: a document names the entity, the ledger gave the address | "ChainTrail matched this address to …: the app's own inference … a lead, not proof" |

The basis is wording, not trust: confidence stays as ADR-0008 sets it, and a label is never a fact
of the ledger, whatever its basis. A pack without `basis` is worded as before ("third-party label").
`ct_core::Claim::Attribution`, and with it every stored trace report, is unchanged: the basis
travels in the pack, the label index and the label views only.

### 2. A label can have a time
A group may state `role` (what the source calls the address), `listed_from` and `listed_to` (ISO
dates). An address the source listed and lists no more is **kept**, with `listed_to` set to the date
of the last file that listed it and its confidence lowered to medium: transfers made while it was
listed went to that entity, and deleting the label would lose that. The UI says the time. The trace
note carries the role and dates.

Not yet done, and stated so in the UI wording: the trace engine does not compare a transfer's time
with the listing time. Until it does, an ended listing is medium confidence everywhere: it still
stops a trace at the default stop level, and the lead's note says for which time it held. Making
endpoint decisions time-aware is a change to TRACING.md and needs its own record.

### 3. Exchanges' own publications, read directly
`tools/import_exchanges.py` reads the address lists exchanges publish so that their reserves can be
verified, each from the exchange's own address, and writes one pack per exchange (`ex-<id>.toml`,
`basis = "entity_published"`, confidence high per ADR-0008). First run, 2026-12-12: Binance 350,
OKX 11,218, Bybit 265, HTX 27, SwissBorg 55, Bitstamp 11 addresses on our six chains.

- **Terms.** Only addresses and the exchange's own description of them are taken: facts, published
  for anyone to verify. None of the six publications states a licence; HTX's file sits in an MIT
  repository. We take no logos, prose or balances, name the publication and its date in every pack,
  and read each source at most once per run with a pause between sources. Third-party copies of
  these lists (DefiLlama, Dune, explorers) are not used, only the exchange's own file. This is the
  same position ADR-0008 took for the 2022 lists.
- **Checks before a pack is written.** Every address must pass its checksum (Base58Check, Bech32,
  EIP-55 where mixed case, Tron Base58Check); more than 5% invalid means the format changed and the
  pack is left as it was. A file that would end more than half of the listed addresses at once is
  refused until a person has looked (`--allow-shrink`). A source that fails leaves its pack as it
  was and does not stop the others.
- **OKX.** Its file signs each row "I am an OKX address". Rows signed for Okcoin are another
  company and are not taken. Staking rows list validator keys, not addresses. Rows holding under
  10,000 USDT-TRC20 or USDC, about 488,000 of them, are customer deposit addresses: they are OKX's
  by its own signature, but too many for a built-in pack. They are held for the separate large-set
  download (point 6), and serve there as ground truth for measuring a deposit-address rule.
- **EVM addresses with no chain stated** (SwissBorg) are labelled on Ethereum only: a contract
  wallet at the same address on another chain need not be the same owner's.

### 4. Court records: who holds an address, by its role in the document
US forfeiture complaints often name an exchange in clear and print the transaction by which the
victim's exchange account paid out, or the deposit address of the suspect's exchange account. Read
with the ledger, both identify wallets of exchanges that publish nothing (Coinbase, Kraken, Gemini,
Robinhood, Crypto.com, Gate, Nexo). The rule for the reader that will be built on this:

- Only an address whose **role is stated by the document** gets a label, and the label is the role:
  "defendant property" (the caption or an attachment lists it), "deposit address at <exchange>"
  (the text says so in clear), "sending wallet of <exchange>" (derived: the ledger shows which
  address sent the withdrawal the document names; an inference with the transaction as evidence).
- A complaint is an allegation: basis `official_act`, the docket number and filing date as source,
  and the wording "named in <docket> as …". A judgment, where found, is stated as such.
- **Victims' addresses are never stored**, nor any person's name beyond what the caption states.
- Shortened or scanned addresses are not guessed. A document that prints "0xa17…0021" gives nothing.
- A person reviews every court-derived pack before it ships.

**Addendum, 2026-12-13 (the owner read the candidate sets and approved them, "with a warning").**

- **A label can carry a caution.** A pack, or a group in it, states in `caution` what its labels do
  not establish, in the source's terms ("A US court filing names this address as property to be
  forfeited or seized. That is an allegation, not a judgment: …"). The app shows it beside the label
  wherever the label is shown (a "Caution" tag whose text is the caution; in full on the address
  page), and a trace's label note begins with it, so reports print it. A test requires a caution on
  every label of the court, FBI-notice and research packs.
- **A category that states no crime: `forfeiture`, "named in a forfeiture case".** A case caption
  names the address as the property and says nothing of the crime alleged, and no category of ours
  may guess one. Such an address is labelled `forfeiture` at low confidence. It is **not an
  endpoint** and is followed through, like an individual's or a perpetrator's wallet (TRACING.md §2
  and rule 19; the blind reference follows the same sentence). It is not drawn as crime-related.
  Where a document does state the allegation (a complaint, a Justice Department release), the label
  keeps the category of that allegation, with the same caution.
- The six candidate packs and the 28 caption addresses are built in (`data/labels`,
  `SOURCES.md` there). `data/label-candidates` stays as the place for the next sets awaiting review.

The same category and caution serve the US government's official forfeiture notices (forfeiture.gov,
`tools/import_forfeiture_notices.py`): a notice says property was seized or is sought and under which law,
and states no crime of the holder. Only the address and the notice's number are kept, never a person's name.
A tool reads the address from a notice's own line by its checksum; nothing is read out of a filing's prose,
so the reading by a person that this point asks of court-derived packs is the review of the change that
adds or updates the pack.

### 5. No permission requests
Sources that would need someone's written yes (Tronscan tags, Dune's tables, DefiLlama's lists, OLI)
are not pursued. They stay in the register as "needs permission" and are not asked.

### 6. Later stages (each its own change)
1. Official acts beyond OFAC (refresh OFAC, add the lists the register marks usable), the court
   reader of point 4, incident packs from open datasets (roles kept apart: attacker, victim, path).
2. A label update channel: a scheduled workflow regenerates the packs, a signed label set is
   published as a release asset, and the app can fetch it, so labels are newer than the installer.
3. Large sets as a separate download (OKX's full list, BitMEX), and a deposit-address rule measured
   against OKX's signed list before it is used anywhere (ADR-0035 B applies: a rate only above the
   minimum n, never a silent regression).
4. An entity register (one entity under its several names), services and protocols from official
   deployment records, and seeds from the user's own exchange withdrawals.

**Addendum, 2026-12-13 (addresses a document redacts: the owner's decision, "Build in with a warning").**
Point 4 says a shortened address is not guessed. Two published seizures are the exception the owner allowed:
the Colonial Pipeline affidavit redacts the first twelve characters of its addresses and prints the other
thirty, and the Bitfinex statement of facts prints no address. `court-redacted-addresses.toml` holds the five
Bitcoin addresses the ledger matches to them (printed characters, amounts, dates), with a caution on every
label that the match is this project's reading and not the document's statement (and, since the independent
review of 2026-12-18, the basis `derived`, so the tag reads "Our match"). The rule stays for
everything else: an address is completed from the ledger only where a note says exactly how, the owner has
decided it, and the caution states it.

**Addendum, 2026-12-14 (deposit addresses in civil court orders, kept on the ledger's agreement).**
Orders of US district courts in private civil cases (asset freezes, early subpoenas to exchanges) list
addresses under an exchange's name, on the plaintiff's tracing. Such an order alone is weaker than a
government complaint: nobody opposed it and the exchange said nothing. An address is therefore built in
(`court-order-deposits.toml`, Medium, with a caution) only where the ledger agrees with the order: at least
five outgoing transfers read, and every one of them (ether, USDT and USDC on Ethereum; on Bitcoin every
transaction of the newest history page that spends the address, with all its outputs) goes to wallets the
named exchange publishes as its own (`ex-*` packs). Addresses that fail the test, or whose exchange
publishes no wallets (MEXC, Cash App, KuCoin, WazirX and others), wait as candidates at Low
(`data/label-candidates/court-order-deposits-unconfirmed.toml`): a hint that never stops a trace. Cases
are cited by court and number, never by a party's name.

The same test admits addresses that a party's filing in such a case (a complaint, a tracing affidavit)
names under an exchange: there the document only says which exchange to test against, and the ledger
carries the label. On Tron the test reads the address's newest USDT transfers out (200 at most). An
address is taken from a filing only where it stands beside the exchange's name and the passage does
not call it the plaintiff's or a victim's own. The pack's basis is a third party's attribution
(`third_party`), not an official act: the app words it as a lead, with the caution beside it.

**Addendum, 2026-12-15 (the project's own matches are worded as such; independent review of that day).**
`court-exchange-wallets.toml` had `official_act` for the whole pack, so 77 addresses the project found
itself (the wallet that sent a withdrawal a complaint names, matched by hash, amount or date) read as
"An official list names this address … the authority's statement". A group may now state its own `basis`,
which replaces the pack's for its labels, and the new basis `derived` (UI tag "Our match") words such a
label as ChainTrail's inference, not the document's or the entity's statement. Those 11 groups state
`derived` with a caution of their own; the addresses a filing prints beside the exchange keep
`official_act`. A test in `ct-labels` (`builtin.rs`) requires `derived` on every group whose role says it
was inferred or matched, and on the sending and paying wallets of that pack. The co-spend candidates
(ADR-0052) state `derived` too. Confidence is unchanged: the basis is wording, not trust.

**Addendum, 2026-12-23 (a bridge stood among the theft addresses).** `tayvano-thefts.toml` labelled
`0xfceaaaeb8d564a9d0e71ef36f027b9d162bc334e` a theft address, at low confidence, because the notes mark it so. It is
the contract Wanchain documents as its bridge's asset lock address on Ethereum. The tool had checked only that the
address "has sent a transaction", and a contract's count starts at one without its sending any. `import_thefts.py` now
leaves contracts out; an account that hands its calls to a contract (EIP-7702) is still taken. All 319 Ethereum
addresses of the pack were read again: this was the only contract. The new pack `wanchain.toml` holds what the bridge
states for itself, one address on each chain the app reads.

**Addendum, 2026-12-27 (victims' own wallets stood among the theft addresses).** Three addresses of
`tayvano-thefts.toml` were wallets of a theft's victim. The notes list each of them twice, as "Victim" and as "Theft"
(or "Direct Theft", "Primary Theft"): the thief had gathered what the victim held in one of the victim's own wallets.
`import_thefts.py` left out the first line and took the second, so whoever had paid that person or company before would
have been told that their money went to a thief. An address that a line of any note calls the victim's own is now left
out, whatever another line says; "sends to victim for gas" and "Theft from Victim 2" speak of a victim and do not count.
The three are taken out (349 addresses are left) and two more never went in: they were in the notes' changes of
that week. All of the notes' 1,048 such addresses were compared with both packs made from them; the pack of deposit
addresses holds none.

## Consequences
- Current exchange coverage grows by about 11,900 addresses (from 191 of 2022), read from the
  exchanges themselves, and each run keeps the history of what was listed when.
- The label views gain four optional fields; `app/ui/src/api/types.ts` mirrors them; the wording
  lives in `app/ui/src/lib/labelBasis.ts`.
- More labels change which addresses a trace treats as endpoints. The short-trace and scenario sets
  replay with the labels of their recordings; the offline tests pass unchanged with the new packs.
  The live gate (ADR-0015) has not been run on this change: it is the owner's to start.
- The binary grows by about 0.7 MB of label data.
- `tools/test_import_exchanges.py` tests the importer on trimmed copies of the real files (CI).
