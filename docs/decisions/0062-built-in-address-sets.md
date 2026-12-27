# 0062: Large address lists are built in, as address sets

**Status:** Accepted (2026-12-18). The owner's decisions of that day: "I want it shipped with the
program", "All addres should be built into the program", "Even old labels as well if they are not".
Changed by ADR-0087 (2026-12-20): each set is compiled in in a compact form made from its file at build time
(Elias-Fano over each record's first 8 bytes) and searched in place there; the files, counts and digests are
as point 2 says. Changed by ADR-0092 (2026-12-20): the compact sets are no longer compiled in but written into one
data file installed with the program (in its installer, never a download), checked against digests built into
the program before use and memory-mapped; every label still ships with the program.

## Context
Two published lists were held back only for their size: OKX's customer deposit addresses (about
half a million; the rows of its monthly proof-of-reserves file that `ex-okx` leaves out) and
BitMEX's reserve file (about 336,000 Bitcoin addresses). ADR-0044 and the ROADMAP planned them as
optional downloads. The research report on other open tracing tools offered the OKX list that way,
and the owner chose otherwise: a user should have every label the project holds without doing
anything, and a download is one more step and one more host.

The size is the problem to solve. A pack file is TOML parsed into a map at start: half a million
entries would take seconds to parse and hundreds of megabytes, and the index is copied each time
the user's labels are reloaded.

## Decision
1. **No optional downloads.** A label list the project is allowed to ship is built in. This settles
   the ROADMAP item "Large packs as optional downloads" and the "large sets as a separate download"
   part of ADR-0044 point 6.
2. **Address sets.** A pack may hold `[[set]]` entries beside its groups (`ct_labels::AddressSet`).
   A set says what its addresses are (entity, role, category, confidence, basis, dates, like a group),
   names a chain and a file in `data/labels/sets`, and states the file's record count and SHA3-256.
   The file holds each address as its 20 bytes (a Tron address's after the `41` prefix), ascending,
   each once. A Bitcoin set states one `form` and holds the bytes each address of that form stands
   for: 20 for `p2pkh`, `p2sh` and `p2wpkh`, 32 for `p2wsh` and `p2tr`. The same bytes in another
   form are another address, so a lookup asks only the sets of the address's own form. It is compiled into the program as it is; a lookup is a binary search in those bytes.
   Nothing is parsed at start and nothing is copied.
3. **The pack's digest covers the addresses**: it is the digest of the pack file, which states each
   set's SHA3-256. A trace's record of the label data it used therefore still pins every address.
4. **Built-in packs only.** A pack of the user's that names a set is refused with words that say to
   list the addresses in a group.
5. **OKX's deposit addresses** (`okx-deposits`, `tools/import_address_sets.py`): the rows of OKX's
   file signed "I am an OKX address" that hold under 10,000 USDT on Tron or USDC on Ethereum.
   544,641 addresses from the file of 2026-12-03 (528,090 Tron, 16,551 Ethereum), 10.9 MB. Labelled
   "OKX", exchange, high, `entity_published`: OKX states each is its own. The role says what the row
   is: an address OKX lists as its own with a small balance, a customer deposit address as a rule.
   The label does not say which customer: only OKX can.
6. **Never removed.** OKX's file lists an address only while it holds funds; a deposit address that
   was swept is still OKX's. Each run of the tool adds the newest file's addresses to the set.
7. **BitMEX's reserve file** (`bitmex-reserves`, the same tool with `--bitmex`): the addresses of
   BitMEX's file of 2022-11-15, held back until now only for its size. BitMEX no longer serves the
   file, so it is read from GraphSense's TagPacks (MIT, credited in the pack's `via`), which name
   BitMEX's file as their source. 306,707 P2SH and 29,496 P2WSH addresses as two sets (7.1 MB), the
   three P2WPKH addresses as a group. Labelled "BitMEX", exchange, high, `entity_published`. The
   list ends in 2022: an address BitMEX made later is not in it, and the pack says so.
8. **One label per address.** An address another built-in pack labels is left out of a set, and a
   test keeps it so: the count of labelled addresses counts each once, and no two packs word the
   same address differently. (Under one name it may stand in both for a while: addendum of 2026-12-27.)
9. **Compact sets (2026-12-19).** A set of tens of millions of addresses may keep only the first
   `key_bytes` bytes of each (8 or more, fewer than the whole: `ct_labels::SET_KEY_MIN`), sorted and
   each once like a whole set. A lookup compares those bytes of the address asked about. An address
   not in the set matches one of its records only by chance: with 8 bytes kept the odds are about
   the set's count in 2^64 (under one in 10^11 for 30 million addresses), so a trace that asks about
   a few thousand addresses meets a false match about once in 10^8 traces. The records cannot be
   read back as addresses, so such a set lists a few of its addresses in full (`sample`), which its
   test finds with the set's label; a pack that names `key_bytes` without a sample, or a sample
   without `key_bytes`, is refused. First used for WalletExplorer's wallets (ADR-0063 addenda). A
   lookup works out the address's bytes once and compares them with every set of its chain and form.

## Consequences
- The installers grow by about 18 MB (OKX 10.9, BitMEX 7.1), and the repository by that much for each monthly refresh of
  the set (the records are hashes and do not compress). Refresh it when a release is prepared, not
  more often.
- A trace on Tron or Ethereum that reaches one of these addresses ends there, at "OKX", on OKX's own
  statement. Before, it ended there only where the deposit-address rule (ADR-0053) found it.
- The short-trace set and the measured error rates replay with the labels recorded in them and do
  not change.
- Label lookups return owned or borrowed records (`Cow`), since a set's record is made when asked.

## Addendum, 2026-12-27: an address may stand in a set and in a pack's list, under the same name
Point 8 was written when every list was read by hand. Since then the exchanges' own lists are read every week
([ADR-0106](0106-weekly-label-refresh-and-most-wanted-list.md)), and an exchange now and then publishes an address that a set
already names: eight of the 208 new addresses in Bitstamp's list of 2026-12-27 were in `walletexplorer-published-groups`,
under the name Bitstamp. By point 8 each such week would write the set's file again, and that costs more than it gives:
- the repository keeps every version of a set's file whole, up to 23 MB for one address;
- an installed copy that fetches the weekly label file passes over a pack whose set is not the one installed with it
  ([ADR-0130](0130-weekly-label-file.md)), so it would get no more corrections of that pack until the next version;
- and because a set changes, the week's labels waited for a person to read them.

So an address may stand in both **where both name the same holder**. The exchange's own list comes first in every look-up,
as the stronger label, so what a person reads is the same as if the set did not hold the address. Where the two name different
holders, nothing changes: a person reads it first, and the address leaves the set (that address only).
`tools/import_address_sets.py --prune` still takes out every address that is in both. It is run before a release, when the sets
are written again anyway. The test in `ct-labels` holds both parts: the same holder's name, and fewer than one address in ten
thousand counted twice.
