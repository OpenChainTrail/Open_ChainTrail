# 0110: The wallets DefiLlama lists for each exchange

**Status:** Accepted (2026-12-23), built in as `data/labels/defillama-cex-wallets.toml` under the
owner's standing directions of 2026-12-19 (the more labels the better, each with its confidence
shown) and 2026-12-22 (a source that cannot be checked address by address is built in with honest
confidence; the weekly refresh adds and removes). The owner decided on 2026-12-23 to keep the pack, with its
confidence said honestly (the licence question of point 7 was put to them that day). It is one pack file and one tool, removed by deleting them.

## Context
- The names a trace ends at are limited by how many exchange addresses the app knows. On Tron and
  Ethereum the last rounds named no new end, and ADR-0105 found that linking wallets by how they
  move money is now limited the same way: a link needs a labelled address to start from.
- DefiLlama counts what each exchange holds. For that it keeps, in its public adapters repository,
  a list of the exchange's wallets per chain: `cex/index.js` and the files beside it, a dozen older
  files under `projects/`, and `projects/helper/bitcoin-book` for Bitcoin. Exchanges and readers
  send the lists in; a file gives no source for a single address.
- `docs/LABEL_SOURCES.md` had this repository under "needs permission" since 2026-12-12 (it states
  no licence) and used it only as an index. Since then the owner decided twice (2026-12-18,
  2026-12-22) that a list of addresses and names is built in with its source and an honest
  confidence, even where a site's terms restrict reuse or nothing can be checked.

## Decision
1. **What is read.** A clone of `DefiLlama/DefiLlama-Adapters`, as text. The files are JavaScript and
   are never run: `tools/import_defillama_cex.py` follows their braces line by line and takes the
   quoted addresses under an exchange's `owners`, on Bitcoin, Ethereum, Tron, Arbitrum One, OP Mainnet
   and Base. The chain is the key right above `owners`, so an address under `bitcoincash` or
   `ethereumclassic` is not taken, whatever it looks like. No request.
2. **Which adapters.** A table in the tool gives each adapter the exchange's name as the other packs
   write it (73 exchanges on 2026-12-22). Adapters that are no exchange a trace ends at (an issuer of
   exchange-traded products, a lender, a staking reserve, seized funds, a closed exchange's trustee)
   and nine whose name this project could not settle are read past. An adapter the tool does not know
   is not taken and is said in the run's output.
3. **What is left out, and counted.** An address that is not well formed; one listed under two
   different exchanges; one in a built-in address set; and one another built-in pack labels at Medium
   or High (that pack says more). An address that only a Low label names is taken: the stronger label
   is the one a trace shows.
4. **The measurement, made in every run.** For the addresses left out because another pack labels
   them, the tool counts how many that pack also gives to an exchange, and whether it is the same
   one. The run refuses to write a pack when more than 2% name another exchange, when fewer than 200
   could be compared, or when fewer than 40 exchanges were read (the files' form changed).
5. **Medium, third party, with a caution.** The same standing as Tronscan's and Etherscan's tags
   (ADR-0101): a third party's list whose agreement with the exchanges' own publications was measured.
   The caution says that DefiLlama gives no source for a single address, that this project has not
   checked the address itself, and that such a list can hold a wallet kept for a client or shared with
   a partner.
6. **Refreshed weekly** by `tools/refresh_labels.py` on the branch a person reads before it merges
   (a third party's list), under that tool's guards against a source that fails or shrinks.
7. **Licence.** The repository has no licence file and its `package.json` names none. Only addresses
   and the exchange each is listed under are taken, which are facts; the pack and the notices file
   say so and name the source. This is the same accepted risk as the tags of Etherscan and Tronscan,
   and it is noted in `docs/LEGAL_REVIEW.md`; the owner decided on 2026-12-23 to keep the pack.

## Measured (files of 2026-12-22, commit ee21a820)
| | |
|---|---:|
| Addresses listed for the 73 exchanges on the six chains | 3,825 |
| Already labelled at Medium or High by another pack (left out) | 933 |
| of those, the other pack names the same exchange | 929 |
| of those, another name | 4 |
| In a built-in address set (left out, not compared) | 333 |
| Not well formed, or under two exchanges | 0 |
| **Written to the pack** | **2,559** |

- By chain: 1,054 on Ethereum, 247 on Tron, 1,009 on Bitcoin, 109 on Arbitrum One, 81 on OP Mainnet,
  59 on Base.
- The four other names: three addresses listed under OKCoin that Etherscan tags OKX (two companies of
  one group; they are all the OKCoin addresses that could be compared), and one Tron address listed
  under MaskEX that Tronscan tags UEEx (not settled; the other 22 MaskEX addresses another pack names
  agree).
- The 933 are compared mostly with exchanges' own reserve lists (OKX's alone 353), the 2026 copy of
  Etherscan's tags (299), GraphSense's packs and Tronscan's tags. They say how good the lists are
  where they can be compared. The 2,559 written are by construction the ones nothing else names, so
  none of them is checked singly, and for 25 of the 73 exchanges no address at all could be compared.
- Half of the pack is two exchanges: OSL (732 addresses of its two adapters) and Bitkub (540). Bitkub
  had 12 comparable addresses, all the same; OSL had none. OSL's files mark addresses "house-cold",
  "client-cold" and "hot".
- Named ends on the sampled short traces (`named_ends`): 31 of 58 before and after, 38 of 64 with
  same-wallet names before and after. No test trace ends at one of these addresses. What it adds is
  breadth: 44 exchanges get their first Tron address or their first Ethereum address here, and ProBit's
  Ethereum wallet `0xf71afe21…`, at which a real trace ended unnamed (LABEL_SOURCES section 1), is one
  of them.

## Consequences
- A trace that reaches one of these addresses ends there as "labelled", with DefiLlama named as the
  source and the caution beside it. A wrong row in DefiLlama's files would be shown as a third
  party's statement, never as a fact, and the weekly refresh drops it when DefiLlama does.
- The rules that start from labelled exchange wallets (the deposit check, "possibly an address at",
  the start's own sweep) have more to start from. That gain is not measured here.
- Not done: Mt. Gox's trustee addresses in the same book (79, no pack names them) are not an end of a
  trace today and are left for a pack of their own; the nine adapters without a settled name.
