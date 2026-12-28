#!/usr/bin/env python3
"""What a label says to a reader: what the address is thought to be and how sure that is, never who said so (ADR-0169).

The import tools write a pack in its source's terms ("tagged "Binance 14" by Etherscan"). This tool, run after any of
them, rewrites the three texts the app shows (a label's name, its role and its caution) without the source, and keeps the
source's own words in the pack for the project's records: a name or role as it was in the group's `note`, a caution as it
was in a comment above the new one. The app shows neither. A finding is not a source: a sanctions listing, a seizure or a theft
stays, without docket numbers. Running it twice changes nothing.

    python3 -B tools/plain_words.py data/labels           # rewrite (tools/refresh_labels.py does it after every source)
    python3 -B tools/plain_words.py data/labels --check   # name every text that still says its source (CI)
"""

import glob
import hashlib
import json
import os
import re
import sys
import tomllib

UNCONFIRMED = "The service has not confirmed it."
OLD = "The name may be out of date."
CUSTOMER = "A deposit address at a service belongs to whichever customer was given it."
ALLEGED = ("That is an allegation, not a judgment: it does not say who holds the keys, and a person who held or received "
           "these funds may have done nothing wrong.")
SHARED = ("Most addresses of a service's wallet are deposit addresses it gave its customers: the service holds the coins, "
          "the customer is whoever was given the address. Another owner's address can be joined to a wallet by mistake.")
CRIME = "It has not been verified, and it says nothing about who controls the address."
TAG = f"The service has not confirmed that this address is its own. {OLD}"

# A pack's caution, by pack id.
CAUTIONS = {
    "codatta-sample": "This name could not be checked. Read it as a pointer to look into, not as a finding.",
    "cospend-exchange-wallets": "Inferred: spent in one transaction with addresses tied to this exchange (common-input "
                                "ownership). The exchange has not confirmed the address.",
    "cospend-published-wallets": "Inferred: spent in one transaction together with an address of this exchange (common-input "
                                 "ownership). The exchange has not confirmed this address, and a transaction that several "
                                 "owners sign together would join their addresses.",
    "court-case-captions": f"The United States seeks to forfeit what was held at this address. {ALLEGED}",
    "court-defendant-property": f"The United States seeks to forfeit or seize what was held at this address. {ALLEGED}",
    "court-exchange-statements": "One of the exchange's own addresses in July 2023. It may have retired some since.",
    "court-exchange-wallets": "The exchange has not confirmed the address. That it is the exchange's is an allegation, not a "
                              "finding.",
    "court-order-deposits-unconfirmed": "The exchange has not confirmed the address, and the ledger does not confirm it.",
    "court-order-deposits": "The exchange has not confirmed the address. Its funds were seen going only to the exchange's "
                            "own wallets.",
    "court-redacted-addresses": "OpenChainTrail's own match, by a part of the address, the amounts and the dates. It is an "
                                "allegation, not a judgment.",
    "court-taiwan-roles": "The role could not be checked. It says what the address was used for in one case, not who owns it, "
                          "and money it paid on can have reached people who had no part in it.",
    "defihacklabs-attackers": "The sender of an attack transaction. Some senders are front-running bots, or returned the funds.",
    "defillama-cex-wallets": "The exchange has not confirmed this address. It can also be a wallet the exchange keeps for a "
                             "client or shares with a partner. OpenChainTrail has not checked this address itself.",
    "deribit-deposits": "OpenChainTrail's own match, not Deribit's statement: the address was seen paying Deribit's own wallet. "
                        "A deposit address belongs to whichever customer was given it; only Deribit can say whose it is.",
    "etherscan-scams": "Not verified. The address can be a contract, and money it paid on can have reached people who had no "
                       "part in it.",
    "etherscan-tags": TAG,
    "exchange-incident-wallets": "OpenChainTrail's match, not the exchange's statement: the wallet paid the thief's address "
                                 "during a theft at the exchange. The exchange stopped using such wallets after the theft.",
    "fbi-notices": "An attribution, not a court finding.",
    "forfeiture-notices": "Seized funds were held at this address, or the United States seeks to forfeit what is there. That "
                          "states no crime of the holder and is not a judgment: anyone with a claim may still contest it, and "
                          "a person who held or received these funds may have done nothing wrong.",
    "gs-africrypt": f"Thought to belong to the Africrypt case. {CRIME}",
    "gs-alqaeda-forfeiture": "The United States seeks to forfeit what was held at this address. That is an allegation, not a "
                             "judgment, and the address is not on a sanctions list by this label.",
    "gs-binance-hack-2019": f"Thought to belong to the 2019 Binance hack. {CRIME}",
    "gs-cryptoscamdb": "Reported once as a scam or phishing address. The report has not been verified.",
    "gs-defi-fraud-thesis": "Thought to be fraudulent. It has not been verified.",
    "gs-electrum-phishing": f"Thought to belong to the Electrum phishing attack. {CRIME}",
    **{f"gs-etherscan-{k}": TAG for k in ("exchanges", "gambling", "markets", "miners", "mixers", "labels")},
    "gs-hacks": "Thought to belong to a hack of a service, as the service's wallet or the thief's. It has not been verified.",
    "gs-lazarus-fbi": "An attribution to the Lazarus Group, not a court finding.",
    "gs-plustoken": f"Thought to belong to PlusToken. {CRIME}",
    "gs-ponzi-schemes": f"Thought to belong to a Ponzi scheme. {CRIME}",
    "gs-ransomware-2019": f"Thought to have received ransom payments. {CRIME}",
    "gs-ransomwhere": f"Thought to have received ransom payments. {CRIME}",
    "gs-ronin-exploit": "Thought to belong to the 2022 bridge exploit. It says nothing about who controls the address.",
    "gs-tornado-cash": "The United States listed Tornado Cash on 2022-08-08 and took it off the sanctions list on 2025-03-21. "
                       "This label says the contracts are Tornado Cash's, not that they are sanctioned now.",
    "gs-twitter-hack-2020": f"Thought to belong to the 2020 Twitter hack scam. {CRIME}",
    "gs-walletexplorer": f"{UNCONFIRMED} The name dates from 2016 or before and may be out of date.",
    "kucoin-rollup-wallets-2022": "One of the exchange's hot and cold wallets on 11 November 2022. It may have retired the "
                                  "wallet since. The chain is OpenChainTrail's own reading, from the balance there.",
    "ledger-wallets-reported": f"{UNCONFIRMED} OpenChainTrail's own match: the address was spent together, directly or through "
                               f"other addresses, with the wallet's other addresses. {SHARED}",
    "ledger-wallets": f"{UNCONFIRMED} OpenChainTrail's own match: the address was spent together, directly or through other "
                      f"addresses, with the wallet's other addresses. {SHARED} If the wallet's name is wrong, so is this one.",
    "matched-company-wallets-reported": f"OpenChainTrail's own match, from how the address is used. {UNCONFIRMED}",
    "matched-company-wallets": f"OpenChainTrail's own match, from how the address is used. {UNCONFIRMED} {CUSTOMER}",
    "named-wallets": f"OpenChainTrail's own match, from how the address is used. {UNCONFIRMED} {CUSTOMER}",
    "named-wallets-reported": UNCONFIRMED,
    "oss-directory": "Said to be the project's own. It has not been checked.",
    "poison-operators": "OpenChainTrail's own finding from how the wallet behaves. It says what the wallet did on certain days, "
                        "not who holds it, and these wallets are not one operator's. That it paid for copied addresses does "
                        "not show that any one payment was stolen.",
    "romiti-mining-pools-2019": "The pool has not confirmed the address, and pools often use an address for a short time only.",
    "samourai-coinjoin-users": "Thought to be a user of a privacy wallet, which says nothing of any wrongdoing.",
    "service-published-wallets": "One of the service's own addresses in December 2026. A service can retire an address without "
                                 "saying so.",
    "sextortion-spam": "Printed in sextortion spam e-mails. It says nothing about who controls the address.",
    "shapeshift-dao-treasury": "The ShapeShift DAO's own treasury. It is not the ShapeShift exchange of 2014 to 2021 and holds "
                               "no customer's funds, so a payment that arrives here is the DAO's income or its own funds, not "
                               "a customer's deposit.",
    "shapeshift-deposits-2019": "ShapeShift has not confirmed it. The address was given to one customer for one swap; what was "
                                "paid in left ShapeShift as another coin, to an address only its records name. ShapeShift "
                                "stopped holding customers' funds in 2021.",
    "tayvano-service-deposits": UNCONFIRMED,
    "tayvano-thefts": "Not confirmed by a court or by any service named.",
    "thorchain-past-vaults": "OpenChainTrail's own match, not the network's statement. A vault passes swaps on: whoever was "
                             "paid in the end stands in the network's own record of the swap.",
    "tornado-cash-pools": "The United States listed Tornado Cash on 2022-08-08 and took it off the sanctions list on "
                          "2025-03-21. This label says the contracts are Tornado Cash's, not that they are sanctioned now.",
    "tronscan-tags": TAG,
    "walletexplorer-published-groups": f"The exchange has not confirmed it. OpenChainTrail's own match: the address was spent "
                                       f"together, directly or through other addresses, with addresses of the exchange. {SHARED}",
    "walletexplorer-wallets": f"{UNCONFIRMED} The address was spent together, directly or through other addresses, with the "
                              "wallet's other addresses. Another owner's address can be joined to a wallet by mistake.",
}
for k in ("tron-deposit-addresses", "tron-deposit-addresses-reported"):
    CAUTIONS[k] = ("OpenChainTrail's own match: every wallet that lent this address energy or paid its fee serves this one "
                   "service, and it paid no other service's wallet. On days not used to make the rule, 299,472 such matches "
                   f"were right and 38 wrong. {UNCONFIRMED} A deposit address belongs to whichever customer was given it: "
                   "the service holds the coins, and only the service can say whose the address is.")

LISTED = "Garantex is on the sanctions lists of the United States, the United Kingdom and the European Union"
MARKET = "The name of a market for illegal goods says nothing about who was given this address or why they paid."
LOW = "Low: one sign only, so this name never ends a trace."
# A group's own caution: the first pattern found in it decides. `None` keeps the pack's.
GROUP_CAUTIONS = [
    (r"^An affidavit filed in a US court says this address held bitcoin taken", "Said to have held bitcoin taken from the Silk "
     "Road market by fraud. That is an allegation, not a judgment, and it does not say who holds the keys."),
    (r'"appear to represent Bitcoin', "Transfers to this address from Silk Road are said to be stolen bitcoin. That is an "
     "allegation, not a judgment, and it does not say who held this address."),
    (r"^A US forfeiture complaint says stolen funds", "Stolen funds are said to have been sent to this address. That is an "
     "allegation, not a judgment, and it does not say who holds the keys."),
    (r"collected donations for Hamas", "Said to have collected donations for Hamas. That is an allegation, not a judgment, and "
     "it does not say who holds the keys."),
    (r"says scammers gave out", "Said to have been given out by scammers to take payments. That is an allegation, not a "
     "judgment, and it does not say who holds the keys."),
    (r"identifies the Bitcoin Fog wallet", "The name says nothing about who paid into the mixer."),
    (r"not the filing's statement", "OpenChainTrail's own match, from the transactions on the ledger. The exchange has not "
     "confirmed the address."),
    (r"on the word of a tracing", "The exchange has not confirmed the address, and the name rests on one sign only."),
    (r"lists this address as one of its operating wallets", f"{LISTED}. That this address is one of its operating wallets is an "
     "allegation, not a judgment."),
    (r"tags this address as a customer's deposit address", "The exchange has not confirmed it. The address is one customer's: a "
     "payment into it went to that customer's account at the exchange, and the exchange alone knows whose."),
    (r"one key holds it on (this|both) chain", "Named by what is known of the same address on another chain: it is an ordinary "
     f"account, so one key holds it on both. {TAG}"),
    (r"^OpenChainTrail's match, not the exchange's list: CoinEx", "OpenChainTrail's match, not the exchange's statement: this "
     "wallet paid the thief during the theft at CoinEx of 2023-09-12. The hot wallet's key had leaked and what was left was "
     "moved that day: a transfer to this wallet after 2023-09-12 may not have reached CoinEx."),
    (r"^OpenChainTrail's match, not the exchange's list: KuCoin", "OpenChainTrail's match, not the exchange's statement: this "
     "wallet paid the thief during the theft at KuCoin of 2020-09-26. The wallets were retired that day because their keys had "
     "leaked: a transfer to this wallet after 2020-09-26 may not have reached KuCoin."),
    (r"Rapira Group LLC", "The United Kingdom put Rapira Group LLC under an asset freeze on 2026-05-26. OpenChainTrail matched "
     f"this address to Rapira; the listing does not print it. {CUSTOMER}"),
    (r"this address itself is not named there", f"OpenChainTrail's own match. {LISTED}; this address itself is not named there."),
    (r"^(?=.*market for illegal goods)(?=.*Reported only)", f"{CAUTIONS['ledger-wallets']} {MARKET} {LOW}"),
    (r"^(?=.*shared spending)(?=.*Reported only)", f"{CAUTIONS['ledger-wallets']} {LOW}"),
    (r"^(?=.*market for illegal goods)(?=.*shared spending)", f"{CAUTIONS['ledger-wallets']} {MARKET}"),
    (r"^Arkham Intelligence.*Low: one sign", f"{UNCONFIRMED} {LOW}"),
    (r"the test its note names.*Low: one sign", f"{CAUTIONS['named-wallets']} {LOW}"),
]

COURT = (r"(?:[A-Z]\.(?:[A-Z]\.)*(?: ?[A-Z][a-z]+\.?)?|D\. [A-Z][a-z]+\.?|M\.D\.|W\.D\.|N\.D\.|S\.D\.|E\.D\.|CourtListener)")
FORFEIT = "Property in a US forfeiture case"


def _case(found):
    """A forfeiture case by its year, where the source gives it, and a number of our own, made from the court's number: two
    cases never read as one, and one case has the same name wherever it is listed."""
    old = found[0]
    docket = re.search(r"\d:\d\d-(?:cv|cr|mj|mc)-\d+", old, re.I)
    year = (re.search(r"(?:filed|warrant of|-)\s?(20\d\d)\b", old) or re.search(r"\b\d:(\d\d)-(?:cv|cr|mj|mc)-", old, re.I)
            or re.search(r"\b(\d\d)(?:-sz-|-FBI-| CR\. | Civ\. | M |-\d{5}-)", old))
    number = int(hashlib.sha256((docket[0].lower() if docket else old).encode()).hexdigest(), 16) % 100_000
    known = f"20{year[1][-2:]}, " if year else ""
    return f"{FORFEIT} ({known}our no. {number:05})"


ENTITIES = [
    (r"^(?:Defendant property|Property to be seized|Property named in a forfeiture case|Property in a US forfeiture notice)\b.*$",
     _case),
    (r"^Stolen funds, .*first addresses the stolen funds went to$", "Stolen funds: the first addresses they went to"),
    (r"^Silk Road \(2012\): addresses a forfeiture complaint says received", "Silk Road (2012): addresses said to have received"),
    (r"^(Colonial Pipeline ransom \(2021\)): the FBI's \"Subject Address\"$", r"\1: address it was seized at"),
    (r"^(Colonial Pipeline ransom \(2021\)): addresses on the affidavit's trail$", r"\1: addresses on its way"),
    (r"^(Theft of \d{4}-\d\d-\d\d) \(per public research notes\)$", r"\1"),
    (r"^(Bybit theft of 2025-02-21 \(North Korean TraderTraitor actors), per the FBI\)$", r"\1)"),
    (r"^Reported scam address \(the report names only a contact address\)$", "Reported scam address (one report only)"),
    (r"^(?:MEXC: )?Mexc\.com(?: \d+)?$", "MEXC"),
    (rf" \({COURT}[^()]*\d[^()]*\)$", ""),
]

ROLES = [
    (r"^tagged (\".*\") with a number by .*$", r"known as \1 with a number"),
    (r"^deposit address of a customer, tagged (\".*\") by .*$", r"deposit address of a customer, known as \1"),
    (r"^the same key as the account tagged (\".*\") on its page .*$", r"known as \1 on another chain; the same key holds it here"),
    (r"^tagged (\".*\") on its page .*; the same key holds it on Ethereum$",
     r"known as \1 on another chain; the same key holds it here"),
    (r"^tagged (\".*\") by .*$", r"known as \1"),
    (r"^tagged so by .*$", "reported for this"),
    (r"^sent the transaction DeFiHackLabs reproduces as the attack$", "sent the attack transaction"),
    (r"^listed among .* wallets in DefiLlama's adapter for the exchange$", "wallet of the exchange"),
    (r"^named as (.*?) in Codatta's sample.*$", r"thought to be \1, not checked"),
    (r"^input address of a transaction that spends a wallet the exchange publishes", "address spent together with a wallet of the "
     "exchange"),
    (r"^listed on .* proof-of-reserves page with a balance", "reserve wallet with a balance"),
    (r"^(address of .*) in a criminal judgment, as the data set has it$", r"said to be the \1"),
    (r"^(deposit address of one swap, 2019 to 2020), as a research data set names it$", r"\1"),
    (r"^address (.*?) lists as its own, holding under (.*?) when listed \(a customer deposit address, as a rule\)$",
     r"address at \1 (a customer's deposit address, as a rule)"),
    (r"^wallet in .* list of its hot and cold wallets of (\d+ \w+ \d{4}).*$", r"hot or cold wallet, \1"),
    (r"^institutional address .*? said it uses", "institutional address"),
    (r" the project lists as deploying its contracts$", " that deploys the project's contracts"),
    (r" the project lists as its own$", " of the project"),
    (r"; owner per the registry: ", "; owner: "),
    (r" contract \(.*?'s documentation: (.*)\)$", r" contract (\1)"),
    (r" \((?:stated in a court filing|named in a case caption)\)$", ""),
    (r"^named in an official forfeiture notice$", "held by the United States, or sought by it"),
    (r"^property the case caption names$", "property the United States seeks to forfeit"),
    (r"^address the defendant property was seized from.*$", "address the property was seized from"),
    (r"^(?:defendant property|property to be seized).*previously stored at the address$", "bitcoin the United States seeks was "
     "held here before"),
    (r"^(?:defendant property|property to be seized)\b.*$", "property the United States seeks to forfeit"),
    (r"^address paragraph 15 of a forfeiture complaint names as receiving", "address said to have received"),
    (r"^address paragraph 34 and the next say the stolen funds were sent to$", "address the stolen funds are said to have gone to"),
    (r"^address the affidavit says collected donations", "address said to have collected donations"),
    (r"^address the affidavit says scammers gave out for payments$", "address scammers are said to have given out for payments"),
    (r"^address the affidavit traces the ransom through$", "address the ransom is said to have passed through"),
    (r"^fbi list$", "theft"),
    (r"^holding or having held assets from the theft, .*\(the FBI's words\)$", "held or holds assets from the theft"),
    (r"^(DAO treasury on .*), as the source of ShapeShift's app names it$", r"\1"),
    (r" \(matched: it paid the address \S+ incident notice names\)$", " (matched)"),
    (r"^cold wallet of the reserve Block names (\".*\"), in Block's proof of reserves$", r"cold wallet of the reserve \1"),
    (r", in Block's proof of reserves$", ""),
    (r"^listed wallet$", "wallet of the exchange"),
]

# What a role or a caution may not say. A name is held to fewer words (`NAMED`): an explorer's own donation address or a
# copied explorer's site is rightly called after it.
SOURCES = re.compile(
    r"arkham|tronscan|etherscan|walletexplorer|graphsense|defillama|l2beat|codatta|whale.?alert|growthepie|bitcoin-data|"
    r"cryptoscamdb|courtlistener|zachxbt|tayvano|defihacklabs|ransomwhere|oss directory|justice\.gov|data ?set|researcher|"
    r"block explorer|name tag|\btagged\b|per the registry|lists? (?:it|as its own|this address)|publish|affidavit|complaint|"
    r"court filing|court order|\bper the\b|'s words|as the source|incident notice|proof of reserves|\bcaption|the filing|"
    r"its note|press release|news report|blog post|thesis|forum post|"
    r"\d:\d\d-(?:cv|cr|mj|mc)-\d|https?://", re.I)
NAMED = re.compile(r"arkham intelligence|courtlistener|research notes|affidavit|complaint|court case|\bcaption|seizure warrant|"
                   r"\bper (?:the|public)\b|\d:\d\d-(?:cv|cr|mj|mc)-\d|\b\d\d-sz-\d|\d Cr\. \d|\bdocket\b", re.I)
KEEP = "In its source's words: "


def _first(table, text):
    for pattern, new in table:
        if re.search(pattern, text):
            return re.sub(pattern, new, text)
    return text


def q(text):
    return json.dumps(text, ensure_ascii=False)


def _value(line):
    return next(iter(tomllib.loads(line).values()))


def rewrite(text):
    """The pack's text with the three shown fields in plain words."""
    pack = tomllib.loads(text).get("pack", {}).get("id", "")
    out, block, table = [], [], None

    def flush():
        """One [[group]], [[set]] or [pack] with its fields rewritten."""
        nonlocal block
        said = []
        for n, line in enumerate(block):
            m = re.match(r"(entity|role|caution) = [\"']", line)
            if not m:
                continue
            key, old = m[1], _value(line)
            if key == "caution":
                new = (CAUTIONS.get(pack, old) if table == "pack"
                       else next((t for p, t in GROUP_CAUTIONS if re.search(p, old)), old))
                if new != old:
                    block[n] = f"# {KEEP}{old}\ncaution = {q(new)}"
                continue
            new = _first(ENTITIES if key == "entity" else ROLES, old)
            if new != old:
                block[n] = f"{key} = {q(new)}"
                said.append(old)
        if said and table in ("group", "set"):
            words = KEEP + " | ".join(said)
            at = next((n for n, line in enumerate(block) if re.match(r"note = [\"']", line)), None)
            if at is not None:
                block[at] = f"note = {q(_value(block[at]).rstrip() + ' ' + words)}"
            else:
                last = max(n for n, line in enumerate(block) if re.search(r"^(entity|role|caution|category) = ", line, re.M))
                block.insert(last + 1, f"note = {q(words)}")
        out.extend(block)
        block = []

    for line in text.split("\n"):
        head = re.match(r"\[\[?(\w+)\]?\]\s*$", line)
        if head:
            flush()
            table = head[1]
        block.append(line)
    flush()
    return "\n".join(out)


def restore(group):
    """A group as its source worded it: name, role and note from before `rewrite`. An import tool that finds its earlier
    groups again by their names reads them through this."""
    note, _, words = group.get("note", "").partition(KEEP)
    g = dict(group)
    for old in words.split(" | ") if words else []:
        for key, table in (("entity", ENTITIES), ("role", ROLES)):
            if _first(table, old) == group.get(key) and old != group.get(key):
                g[key] = old
    if words:
        g.pop("note")
        if note.strip():
            g["note"] = note.strip()
    return g


def said(text):
    """Every shown text of a pack that still names its source: (field, words)."""
    d = tomllib.loads(text)
    rows = [d.get("pack", {})] + d.get("group", []) + d.get("set", [])
    return [(k, r[k]) for r in rows for k in ("entity", "role", "caution")
            if isinstance(r.get(k), str) and (NAMED if k == "entity" else SOURCES).search(r[k])]


def apply(folder, names=None):
    """Rewrite the packs of a folder (or the files named). Returns the files changed."""
    changed = []
    for path in sorted(glob.glob(os.path.join(folder, "*.toml"))):
        if names is not None and os.path.basename(path) not in names:
            continue
        with open(path, encoding="utf-8") as f:
            old = f.read()
        new = rewrite(old)
        if new != old:
            tomllib.loads(new)
            with open(path, "w", encoding="utf-8") as f:
                f.write(new)
            changed.append(os.path.basename(path))
    return changed


def check(folder):
    bad = []
    for path in sorted(glob.glob(os.path.join(folder, "*.toml"))):
        with open(path, encoding="utf-8") as f:
            bad += [(os.path.basename(path), k, t) for k, t in said(f.read())]
    return bad


def main():
    args = [a for a in sys.argv[1:] if a != "--check"]
    if len(args) != 1:
        sys.exit(__doc__)
    if "--check" not in sys.argv:
        changed = apply(args[0])
        print(f"{len(changed)} packs rewritten")
    bad = check(args[0])
    for pack, key, text in bad[:40]:
        print(f"{pack}: the {key} says its source: {text[:160]}")
    if bad:
        sys.exit(f"{len(bad)} texts still say where a name comes from: add their words to tools/plain_words.py")


if __name__ == "__main__":
    main()
