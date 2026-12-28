#!/usr/bin/env python3
"""Convert an allowlisted subset of GraphSense TagPacks into ChainTrail label packs.

Usage:
    git clone --depth 1 https://github.com/graphsense/graphsense-tagpacks /tmp/gs
    python3 -B tools/import_graphsense.py /tmp/gs data/labels

Only packs listed in PACKS are imported. Each one was reviewed for where its data comes
from (docs/DATA_SOURCES.md): governments, the entity itself, or published research.
Packs derived from sites whose terms forbid reuse (e.g. explorer label pages) are listed in
EXCLUDED with the reason. The tool also writes its section of data/labels/SOURCES.md.

Requires PyYAML. Addresses are validated (checksums included, EIP-55 for mixed-case
Ethereum addresses; see tools/label_addresses.py); invalid ones are skipped and reported.
Only Bitcoin, Ethereum and Tron addresses are kept. Tags and addresses a review found to be
wrong (e.g. an exchange's Ethereum Classic wallet listed with currency ETH, or a testnet
contract) are skipped per pack (`skip_labels`, `drop`) and listed in SOURCES.md.

A tag whose currency names one chain but whose address has another chain's form (BTC or TRX
with a 0x address) is skipped and counted (`currency_mismatch`). A USDT or USDC tag on an EVM
address says nothing about which EVM chain holds it, while the pack files it under Ethereum:
the tool stops on such an address unless it is already in the pack being regenerated (the
packs as written were checked on Ethereum, SOURCES.md "Corrections") or in REVIEWED_TOKEN_TAGS.
To review one, check on Ethereum that the address is used there by the entity named (code,
nonce, balance, token transfers), then add it to REVIEWED_TOKEN_TAGS with what was found, or
to the pack's `drop` with the reason.
"""

import fnmatch
import glob
import json
import os
import re
import subprocess
import sys
import tomllib

import yaml

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402
from import_address_sets import WE_CATEGORY  # noqa: E402
from label_addresses import classify  # noqa: E402

GRAPHSENSE_REPO = "https://github.com/graphsense/graphsense-tagpacks"
VIA = "GraphSense TagPacks (MIT licence), " + GRAPHSENSE_REPO

# GraphSense confidence levels -> ours.
CONFIDENCE = {
    "ownership": "high",
    "authority_data": "high",
    "service_data": "high",
    "ledger_immanent": "high",
    "forensic": "medium",
    "web_crawl": "low",
    "untrusted_transaction": "low",
    None: "medium",
}

# GraphSense categories -> ours. "market" is not among them: GraphSense's vocabulary means a darknet
# market by it, but its copy of Etherscan's "market" page is marketplaces for collectibles and tokens
# (the Ronin Bridge among them), so a pack says itself what its markets are (`tag_category`), and the
# tool stops on a category nobody has mapped.
CATEGORY = {
    "exchange": "exchange",
    "mixing_service": "mixer",
    "coinjoin": "mixer",
    "miner": "mining_pool",
    "defi": "defi",
    "defi_lending": "defi",
    "defi_dex": "dex",
    "defi_bridge": "bridge",
    "bridge": "bridge",
    "gambling": "gambling",
    "wallet_service": "wallet_service",
    "payment_processor": "payment_processor",
    "service": "unknown_service",
    "user": "individual",
}

# GraphSense abuse types -> ours. Abuse wins over category: it says what the address did.
ABUSE = {
    "ransomware": "ransomware",
    "scam": "scam",
    "phishing": "scam",
    "ponzi_scheme": "scam",
    "sextortion": "scam",
    "service_hack": "hack",
    "hack": "hack",
    "terrorism": "terrorist_financing",
    "sanction": "sanctioned",
}

# A token's contract on one of Etherscan's pages by kind ("BNB (BNB)", "Tornado.Cash: TORN Token"): the
# page groups it with the exchange, pool or mixer it is named after, but the contract is none of them.
ETHERSCAN_TOKEN = re.compile(r"\([^()]*\)\s*$|\bToken\b|^Binance USD$")
TOKENS_ARE_NO_SERVICE = [(ETHERSCAN_TOKEN, "unknown_service")]

DEFI_REVIEW = {
    "defi-protocols_instadapp.yaml": dict(skip_labels=(
        r"^instadapp_polygon[-_]",
        "InstaDapp's \"polygon\" contracts are Polygon deployments: no code on Ethereum, or a "
        "different contract at the same address")),
    "defi-protocols_sushiswap.yaml": dict(drop={
        a: "listed as a SushiSwap Furo router, but no code or activity on Ethereum"
        for a in ("0xf30cf8d373d78d7964a2f7793b730bf7ae0970a8", "0x312a8e33d78d3ab79e62971e86e5e8c9c5e28d64")}),
}

# Etherscan's public name tags as GraphSense copied them (ADR-0063). Two copies, by the repository's
# history: the label cloud (added 2021-03-29, its file dated 2021-11-04) and the five lists by kind
# (exchange, gambling, market, miner, mixing service), added on 2022-09-05 and 2022-09-06. GraphSense's
# later edits of those files linked "actors" and changed no tag, so the date of a pack is the date its
# tags entered the repository, not the file's `lastmod` (the exchange file's says 2023-08-16: the same
# 646 addresses and names as on 2022-09-06).
def etherscan(when, as_of=None):
    spec = dict(
        basis="third_party", confidence="low",
        licence="MIT (GraphSense TagPacks); the tags are Etherscan's, whose terms of service restrict reuse "
        "of its content (built in by the owner's decision, ADR-0063)",
        caution=f"Etherscan, a block explorer, showed this name tag {when}; Etherscan does not say how "
        "it knows, and the name may be out of date.")
    if as_of:
        spec["as_of"] = as_of
    return spec


ETHERSCAN_2021 = etherscan("in 2021")
ETHERSCAN_2022 = etherscan("by September 2022, when GraphSense copied it", as_of="2022-09-06")

# Etherscan's list of exchange tags holds two kinds of thing: an exchange's wallets ("Binance 14",
# "Bithumb", "Kraken 4") and whatever else carries an exchange's name (its token's contract, a
# deployer, a charity, a market maker's account). The wallets are Medium (ADR-0101 point 6: every
# one of them that an exchange also publishes itself carries the same exchange's name); the rest
# stay Low, so they never end a trace. A wallet tag is a name with at most a number after it:
# nothing after a colon, no "(TICKER)", none of the words below.
ETHERSCAN_EXCHANGE_WALLET = re.compile(
    r"^(?!.*(:|\(|\b(Token|Contract|Deployer|Charity|Pool|USD|Wintermute|Peatio|Blockfolio)\b))"
    r"\S.*$")

# OFAC listed Tornado Cash and lifted the listing; shown beside every Tornado Cash label (this
# tool's pack and tools/import_official.py's tornado-cash-pools say the same).
TORNADO_CAUTION = ("OFAC listed Tornado Cash on 2022-08-08 and removed it from the SDN list on "
                   "2025-03-21. This label says the contracts are Tornado Cash's, not that they "
                   "are sanctioned now.")

# Reviewed packs. Optional keys: entity (fixed entity name; the GraphSense label becomes
# the note), category / confidence (overrides), label_category (per-label override),
# category_labels ([(regex, category)]: the category of tags whose label matches, before all others),
# tag_category ({GraphSense category: ours}, for this pack only), rename ({GraphSense label: entity}),
# title, description_note (appended to the pack description), basis (who stands behind the
# labels, ADR-0044), caution (what a label does not establish, shown beside it; required for
# every crime category), listed_from / listed_to (the dates the original source listed the
# addresses, on every group, ADR-0044 point 2), licence (the original data's licence where it is not GraphSense's
# MIT),
# skip_labels ((regex, reason):
# tags whose GraphSense label matches are skipped) and drop ({address: reason}). Skips and
# drops come from a review against the chain (2026-11-28: Ethereum JSON-RPC eth_getCode,
# nonce, balance and token transfers) and are listed in SOURCES.md.
PACKS = [
    # Exchanges' own published reserve wallet lists.
    dict(file="exchange-wallets-bitfinexcom.yaml", id="gs-bitfinex-reserves", basis="entity_published", entity="Bitfinex",
         skip_labels=(r"Ethereum Classic|\(Polygon\)",
                      "Bitfinex lists these as Ethereum Classic or Polygon wallets (the ETC ones were "
                      "never used on Ethereum; the Polygon one is also listed as the ETH hot wallet)")),
    dict(file="exchange-wallets-okx.yaml", id="gs-okx-reserves", basis="entity_published", entity="OKX"),
    dict(file="exchange-wallets-huobi.yaml", id="gs-huobi-reserves", basis="entity_published", entity="Huobi (HTX)"),
    dict(file="exchange-wallets-binance.yaml", id="gs-binance-reserves", basis="entity_published", entity="Binance"),
    # Listed as USDT/USDC reserves without naming the network, and never used on Ethereum
    # (no transactions, no token transfers other than an unsolicited airdrop, no balance;
    # checked 2026-11-28 with Ethereum JSON-RPC and Blockscout): so on another EVM chain.
    dict(file="exchange-wallets-kucoin.yaml", id="gs-kucoin-reserves", basis="entity_published", entity="KuCoin",
         drop={a: "listed for USDT/USDC without the network; never used on Ethereum (checked 2026-11-28)"
               for a in ("0x2a8c8b09bd77c13980495a959b26c1305166a57f",
                         "0xf3f094484ec6901ffc9681bcb808b96bafd0b8a8",
                         "0xa3f45e619ce3aae2fa5f8244439a66b203b78bcc",
                         "0xebb8ea128bbdff9a1780a4902a9380022371d466")}),
    dict(file="exchange-wallets-bybit.yaml", id="gs-bybit-reserves", basis="entity_published", entity="Bybit"),
    dict(file="exchange-wallets-deribit.yaml", id="gs-deribit-reserves", basis="entity_published", entity="Deribit"),
    dict(file="exchange-wallets-cryptocom.yaml", id="gs-cryptocom-reserves", basis="entity_published", entity="Crypto.com"),
    dict(file="service-wallets-checksig.yaml", id="gs-checksig-reserves", basis="entity_published", entity="Checksig"),
    # Binance addresses identified from the 2019 hack (news report): medium.
    dict(file="binance.yaml", id="gs-binance-2019", entity="Binance", confidence="medium",
         basis="third_party"),
    # Mixers and swap services.
    dict(file="mixing_fc2021.yaml", id="gs-mixers-fc2021", basis="research"),
    dict(file="wasabi_collector.yaml", id="gs-wasabi-fees",
         entity="Wasabi Wallet CoinJoin coordinator (fee address)", category="mixer", basis="research"),
    # The source is OFAC's designation, which OFAC has since lifted: the listing dates say for
    # which time an official list named the addresses, and the caution says they are no longer
    # sanctioned (a label must not read as a current official record).
    dict(file="tornado_cash.yaml", id="gs-tornado-cash", entity="Tornado Cash", basis="official_act",
         listed_from="2022-08-08", listed_to="2025-03-21", caution=TORNADO_CAUTION,
         description_note="OFAC designated Tornado Cash on 2022-08-08 (redesignated 2022-11-08) "
         "and removed it from the SDN list on 2025-03-21; the addresses are labelled as Tornado "
         "Cash contracts (mixer), not as sanctioned. See also the tornado-cash-pools pack."),
    # SideShift is an instant swap service, not a mixer.
    dict(file="interpol-real_services.yaml", id="gs-interpol-services", basis="official_act",
         label_category={"sideshift.ai": "swap_service"}),
    # Ransomware.
    dict(file="ransomwhere.yaml", id="gs-ransomwhere", basis="third_party", confidence="low",
         licence="CC BY 4.0: Ransomwhere dataset by Jack Cable, https://zenodo.org/records/6512123 "
         "(via GraphSense TagPacks; filtered to supported chains and converted)",
         caution="Reported to Ransomwhere, a crowdsourced list of ransomware payment addresses; "
         "not verified, and not a finding about who controls the address."),
    dict(file="ransomware.yaml", id="gs-ransomware-2019", basis="research",
         licence="CC BY 4.0: Paquet-Clouston, Haslhofer and Dupont, Ransomware Payments in the "
         "Bitcoin Ecosystem, https://zenodo.org/record/1238041 (via GraphSense TagPacks; filtered "
         "to supported chains and converted)",
         caution="A 2019 research dataset attributes this address to ransomware payments; not a "
         "finding about who controls the address.",
         drop={"17gH1u6VJwhVD9cWR59jfeinLMzag2GZ43": "a mixer's payout wallet by its own "
               "payments, not an address victims pay (checked 2026-12-25)",
               "1ACKcumkx4M3aQisMMLq32EubPkUNiUfTC": "a service gathering its customers' "
               "payments, hundreds of addresses at a time, not an address victims pay (checked 2026-12-25)"}),
    # Hacks and thefts.
    dict(file="binance_hack.yaml", id="gs-binance-hack-2019", entity="Binance hack (2019) attacker",
         basis="third_party", confidence="medium",
         caution="A news report attributes this address to the 2019 Binance hack; not a court finding."),
    dict(file="lazarus2.yaml", id="gs-lazarus-fbi", entity="Lazarus Group (DPRK)", category="hack",
         basis="official_act",
         caution="The FBI attributes this address to the Lazarus Group in a press release (2023); "
         "an attribution by the FBI, not a court finding."),
    dict(file="ronin_bridge.yaml", id="gs-ronin-exploit", category="hack", basis="third_party",
         caution="Ronin's own community alert names this address in the 2022 bridge exploit; it says "
         "what the bridge operator reported, not who controls the address."),
    dict(file="africrypt-hack.yaml", id="gs-africrypt", basis="third_party", confidence="low",
         caution="A news report attributes this address to the Africrypt case; not verified."),
    # Scams.
    dict(file="twitter_hack_scam.yaml", id="gs-twitter-hack-2020", entity="Twitter hack scam (2020)",
         basis="third_party",
         caution="Press and analyst reports name this address in the 2020 Twitter hack scam; not a court finding."),
    dict(file="electrum_phishing.yaml", id="gs-electrum-phishing", basis="third_party",
         caution="Security researchers attribute this address to the Electrum phishing attack; not verified."),
    dict(file="ponzi_scheme.yaml", id="gs-ponzi-schemes", basis="research", confidence="low",
         licence="MIT (GraphSense TagPacks); the original dataset (arXiv 1803.00646) states no data licence",
         caution="A 2018 research dataset attributes this address to a Ponzi scheme; not verified."),
    dict(file="plustoken.yaml", id="gs-plustoken", entity="PlusToken", basis="third_party",
         caution="One blog post attributes this address to PlusToken; not verified."),
    # Terrorist financing (DOJ forfeiture complaint).
    dict(file="aft-alqaeda-forfeit_vc.yaml", id="gs-alqaeda-forfeiture",
         entity="Al-Qaeda campaign (DOJ forfeiture)",
         basis="official_act", confidence="medium",
         caution="A 2020 US civil forfeiture complaint names this address; an allegation, not a "
         "judgment, and it is not a sanctions list."),
    # Built in by the owner's decision of 2026-12-18 (ADR-0063): sets held back before for their
    # evidence or their source's terms. Each says where it comes from; none above Medium, and the
    # crawled ones Low, so they are shown beside a trace and never end one.
    dict(file="walletexplorer.yaml", id="gs-walletexplorer", basis="third_party", confidence="medium",
         # Read one by one: every "market" of this file is a darknet market of its time. What the site
         # files under "Services/others" gets the kind the full copy of the site gives it (WE_CATEGORY).
         tag_category={"market": "darknet"}, label_category=WE_CATEGORY,
         title="WalletExplorer.com wallet names (2016)",
         description_note="WalletExplorer.com's author named these wallets from his own test deposits "
         "and withdrawals; the names have not been updated since 2016.",
         caution="WalletExplorer.com, a third party, named this wallet in or before 2016 from its "
         "author's own test payments; the service itself has not confirmed it.",
         named_by="WalletExplorer.com"),
    dict(file="hacks.yaml", id="gs-hacks", basis="third_party", confidence="low",
         caution="Forum posts and public notes name this address in a hack of a service, as the "
         "service's wallet or the thief's; not verified."),
    dict(file="etherscamdb_tagpack.yaml", id="gs-cryptoscamdb", basis="third_party", confidence="low",
         category="scam",
         # The place a scam was reported in, not who ran it.
         rename={"Telegram": "Scam reported on Telegram", "Google Doc": "Scam reported in a Google document",
                 "Fake DaoStack ICO Telegram": "Fake DaoStack token sale on Telegram"},
         licence="MIT (GraphSense TagPacks); CryptoScamDB (cryptoscamdb.org) states no licence for its data",
         caution="Reported to CryptoScamDB by a member of the public as a scam or phishing address; "
         "a single report, not verified."),
    dict(file="etherscan-label-word-cloud.yaml", id="gs-etherscan-labels", **ETHERSCAN_2021),
    dict(file="etherscan-wordcloud-exchange.yaml", id="gs-etherscan-exchanges",
         category_labels=TOKENS_ARE_NO_SERVICE + [
             (re.compile(r"^(Changelly|Coinswitch|Faa\.st|FixedFloat|ShapeShift|Switchain)\b"), "swap_service"),
             (re.compile(r"^Coinbase: .*Commerce$"), "payment_processor"),
             (re.compile(r"^Binance Pool$"), "mining_pool")],
         raise_labels=(ETHERSCAN_EXCHANGE_WALLET, "medium"), **ETHERSCAN_2022),
    dict(file="etherscan-wordcloud-gambling.yaml", id="gs-etherscan-gambling",
         category_labels=TOKENS_ARE_NO_SERVICE, **ETHERSCAN_2022),
    dict(file="etherscan-wordcloud-market.yaml", id="gs-etherscan-markets",
         # Etherscan's "market" is a marketplace for collectibles, names or tokens, never a darknet one.
         tag_category={"market": "unknown_service"}, category_labels=[(re.compile(r"\bRonin Bridge\b"), "bridge")],
         title="Etherscan market (marketplaces and their tokens)",
         description_note="Marketplaces for collectibles and tokens, such as OpenSea, Rarible and "
         "Decentraland, and the contracts and tokens of their projects; nothing here says darknet market.",
         **ETHERSCAN_2022),
    dict(file="etherscan-wordcloud-miner.yaml", id="gs-etherscan-miners",
         category_labels=TOKENS_ARE_NO_SERVICE, **ETHERSCAN_2022),
    dict(file="etherscan-wordcloud-mixing_service.yaml", id="gs-etherscan-mixers",
         category_labels=TOKENS_ARE_NO_SERVICE, **ETHERSCAN_2022),
    dict(file="defi-fraud-masterthesis.yaml", id="gs-defi-fraud-thesis", basis="research", confidence="low",
         # The thesis's own words: a named hack or exploit is a theft, the rest ("defi fraud") a scam.
         category_labels=[(re.compile(r"hack|exploit|explo$|xploit|exp$|stolen|attack|compromise", re.I), "hack")],
         category="scam",
         skip_labels=(r"^whitehat ", "named by the thesis itself as people who returned the funds"),
         drop={
             "0x11111254369792b2ca5d084ab5eea397ca8fa48b": "1inch's exchange contract (v2), not a fraud",
             "0x11111112542d85b3ef69ae05771c2dccff4faa26": "1inch's aggregation router (v3), not a fraud",
             "0x111111111117dc0aa78b770fa6a738034120c302": "the 1INCH token's contract, not a fraud",
             "0x71c7656ec7ab88b098defb751b7401b5f6d8976f": "Etherscan's own donation address",
             "0xdecaf9cd2367cdbb726e904cd6397edfcae6068d": "MyEtherWallet's donation address",
             "0x4bbeeb066ed09b7aed07bf39eee0460dfa261520": "MyCrypto's donation address",
             "0x4f16bf5d775eb08f8792f38aca8898abd2be7603": "named Upbit's \"savior\" by Etherscan, not the thief",
             "0x83053c32b7819f420dcfed2d218335fe430fe3b5": "named Upbit's \"savior\" by Etherscan, not the thief"},
         caution="A 2022 master's thesis lists this address as fraudulent, mostly after Etherscan's "
         "public tags; not verified."),
    # DeFi protocol contracts (published research dataset and official documentation).
    dict(file="defi-protocols-csh.yaml", id="gs-defi-protocols", basis="research",
         skip_labels=(r"^dydx_.*42$|^instadapp_polygon[-_]",
                      "dYdX contracts with suffix 42 are Kovan testnet deployments and InstaDapp's "
                      "\"polygon\" contracts are Polygon deployments: no code on Ethereum, or a "
                      "different contract at the same address"),
         drop={"0x0000000000000000000000000000000000000000":
               "the zero address (labelled maker_FAUCET) is where tokens are minted from and burnt to",
               "0x40c0c2c565335fa9c4235ac8e1cbfe2c97bac13a":
               "labelled as a Compound interest rate model, but no code or activity on Ethereum"}),
] + [
    dict(file=os.path.join("defi_updated", f), id="gs-" + f[:-5].replace("_", "-").replace("defi-protocols-", "defi-"),
         basis="research", **DEFI_REVIEW.get(f, {}))
    for f in [
        "defi-protocols_uniswap.yaml",
        "defi-protocols_uniswap_pools.yaml",
        "defi-protocols_aave.yaml",
        "defi-protocols_synthetix.yaml",
        "defi-protocols_instadapp.yaml",  # skip_labels below
        "defi-protocols_compound.yaml",
        "defi-protocols_sushiswap.yaml",
        "defi-protocols_curve.yaml",
        "defi-protocols_1inch.yaml",
    ]
]

EXCLUDED = {
    "blender_io.yaml": "a copy of OFAC's list: every address is in our own import of it, which follows delistings",
    "sinbad_io.yaml": "a copy of OFAC's list: every address is in our own import of it, which follows delistings",
    "hydra.yaml": "a copy of OFAC's list: every address is in our own import of it, which follows delistings",
    "lazarus.yaml": "a copy of OFAC's list: every address is in our own import of it, which follows delistings",
    "miners.yaml": "the original dataset (MatteoRomiti/Deep_Dive_BTC_Mining_Pools) has no licence; mining-pools.toml (MIT) is used instead",
    "miners_additional.yaml": "the original dataset (MatteoRomiti/Deep_Dive_BTC_Mining_Pools) has no licence; mining-pools.toml (MIT) is used instead",
    "richest_addresses.yaml": "third-party rich list (bitinfocharts), not the entity's own data",
    "chaininfo.yaml": "third-party rich list, not the entity's own data",
    "exchange-wallets-swissborg.yaml": "taken from a third-party analytics site",
    "BITB_etf.yaml": "news report about a third party",
    "exchange-wallets-bitmex_*.yaml": "336k addresses: built in as the address sets of `bitmex-reserves` by tools/import_address_sets.py (ADR-0062)",
    "samourai.yaml": "36k addresses: built in as the address sets of `samourai-coinjoin-users` by tools/import_address_sets.py (ADR-0063)",
    "sextortion_*.yaml": "71k addresses: built in as the address sets of `sextortion-spam` by tools/import_address_sets.py (ADR-0063)",
    "usdt_blacklist.yaml": "a freeze by the issuer says nothing about the owner (no matching category; would stop traces); planned as a flag from Tether contract events",
    "aidecisions_ofac.yaml": "superseded by our own import of the official OFAC list",
    "ofac.yaml": "superseded by our own import of the official OFAC list",
    "Alt-Right.yaml": "political organisations and individuals; out of scope",
    "lockbit_tattoos.yaml": "web crawl of social media; low quality",
    "forsage.yaml": "web crawl; low quality",
    "coinjoin_bounty.yaml": "untrusted single forum post",
    "eosio-gambling_part*.yaml": "EOS accounts; chain not supported",
    "satoshidice_bch.yaml": "Bitcoin Cash; chain not supported",
    "bitzillions_ltc.yaml": "Litecoin; chain not supported",
    "etherhiding.yaml": "BNB Smart Chain; chain not supported",
    "demo.yaml": "demonstration pack",
    "protonmail.yaml": "single donation address; out of scope",
    "suidlanders.yaml": "organisation donation addresses; out of scope",
}

# ---- conversion -----------------------------------------------------------------------

SUPPORTED_CURRENCIES = {"BTC", "ETH", "TRX", "USDT", "USDC"}

# Currencies of one chain only: a tag of one of them on another chain's address form is wrong.
CURRENCY_CHAIN = {"BTC": "bitcoin", "TRX": "tron"}

# Tokens issued on several EVM chains: a tag of one of them on an EVM address does not say the
# address is used on Ethereum, so each such address is reviewed once (see the module's notes).
MULTICHAIN_TOKENS = {"USDT", "USDC"}

# USDT/USDC-tagged EVM addresses reviewed on Ethereum and kept: {address (lowercase): what the
# review found, with its date}. Addresses already in a pack when this guard came (2026-12-18)
# count as reviewed by the 2026-11-28 review and are not repeated here.
REVIEWED_TOKEN_TAGS = {}


# An e-mail address (with or without "mailto:") or a phone number as a label. A page's address may hold an "@".
PERSONAL = re.compile(r"^(?:mailto:.*|tel:.*|[^\s/@]+@[^\s/@]+\.[^\s/@]+|\+\d[\d ()-]{7,})$", re.I)


def toml_str(s):
    return json.dumps(str(s), ensure_ascii=False)


def pack_ethereum_addresses(path):
    """The Ethereum addresses of a pack this tool wrote before (lowercase); none if it has none."""
    try:
        with open(path, "rb") as f:
            d = tomllib.load(f)
    except FileNotFoundError:
        return set()
    return {a.lower() for g in d.get("group", []) for a in g.get("ethereum", [])}


def convert(gs_dir, spec, known=frozenset()):
    """The pack's text, its address count, the skip counts, the tag pack, the drops matched and
    the USDT/USDC-tagged EVM addresses not reviewed (neither in `known`, the addresses of the
    pack as written now, nor in REVIEWED_TOKEN_TAGS)."""
    path = os.path.join(gs_dir, "packs", spec["file"])
    d = yaml.safe_load(open(path, encoding="utf-8"))
    tags = d.get("tags") or []
    pack_conf = CONFIDENCE.get(d.get("confidence"), "medium")
    groups = {}
    skipped = {"unsupported": 0, "invalid": 0, "currency_mismatch": 0, "skipped_labels": 0, "dropped": 0}
    unreviewed = []
    drop = spec.get("drop", {})
    dropped = set()  # the addresses of `drop` that a tag still names
    skip_re = re.compile(spec["skip_labels"][0]) if spec.get("skip_labels") else None
    for t in tags:
        cur = (t.get("currency") or d.get("currency") or "").upper()
        if cur not in SUPPORTED_CURRENCIES:
            skipped["unsupported"] += 1
            continue
        parsed = classify(str(t.get("address", "")))
        if parsed is None:
            skipped["invalid"] += 1
            continue
        chain, addr = parsed
        if CURRENCY_CHAIN.get(cur, chain) != chain:
            skipped["currency_mismatch"] += 1
            continue
        label = t.get("label") or d.get("label") or d.get("title")
        if skip_re and skip_re.search(str(label)):
            skipped["skipped_labels"] += 1
            continue
        if addr in drop:
            skipped["dropped"] += 1
            dropped.add(addr)
            continue
        if (cur in MULTICHAIN_TOKENS and chain == "ethereum" and addr.lower() not in known
                and addr.lower() not in REVIEWED_TOKEN_TAGS):
            if addr not in unreviewed:
                unreviewed.append(addr)
            continue
        abuse = t.get("abuse") or d.get("abuse")
        theirs = t.get("category") or d.get("category")
        cat = (
            next((ours for pattern, ours in spec.get("category_labels", []) if pattern.search(str(label))), None)
            or spec.get("label_category", {}).get(label)
            or spec.get("category")
            or ABUSE.get(abuse)
            or spec.get("tag_category", {}).get(theirs)
            or CATEGORY.get(theirs)
        )
        if cat is None:
            if theirs is not None:
                sys.exit(f"{spec['id']}: GraphSense category {theirs!r} is not mapped (tag {label!r}); read "
                         "what it holds, then map it in CATEGORY or in the pack's tag_category")
            cat = "unknown_service"
        tag_conf = t.get("confidence")
        conf = spec.get("confidence") or (
            CONFIDENCE.get(tag_conf, pack_conf) if tag_conf else pack_conf
        )
        raised = spec.get("raise_labels")  # (pattern of the labels, their confidence)
        if raised and raised[0].match(str(label)):
            conf = raised[1]
        entity = spec.get("entity") or spec.get("rename", {}).get(label, label)
        if PERSONAL.search(str(label)):
            # A reported scam's label can be the e-mail address it was reported with: a person's data, no name.
            entity, label = spec.get("entity") or "Reported scam address (the report names only a contact address)", None
        note = label if spec.get("entity") and label and label != entity else None
        source = t.get("source") or d.get("source")
        key = (entity, cat, conf, source, note)
        groups.setdefault(key, {"bitcoin": [], "ethereum": [], "tron": []})
        lst = groups[key][chain]
        if addr not in lst:
            lst.append(addr)
    # Pack-level defaults: the most common category/confidence.
    cats = {}
    confs = {}
    for (e, c, cf, s, n), addrs in groups.items():
        k = sum(len(v) for v in addrs.values())
        cats[c] = cats.get(c, 0) + k
        confs[cf] = confs.get(cf, 0) + k
    pack_cat = max(cats, key=cats.get) if cats else "unknown_service"
    pack_cf = max(confs, key=confs.get) if confs else pack_conf
    source = d.get("source") or (
        GRAPHSENSE_REPO + "/blob/master/packs/" + spec["file"].replace(os.sep, "/")
    )
    count = sum(len(v) for g in groups.values() for v in g.values())
    lines = [
        "# Generated by tools/import_graphsense.py from GraphSense TagPacks; do not edit.",
        "[pack]",
        f"id = {toml_str(spec['id'])}",
        f"title = {toml_str(spec.get('title') or d.get('title') or spec['id'])}",
        f"source = {toml_str(source)}",
        f"publisher = {toml_str(d.get('creator') or 'GraphSense')}",
        f"licence = {toml_str(spec.get('licence') or 'MIT (GraphSense TagPacks); facts attributed to the original source')}",
    ]
    as_of = spec.get("as_of") or d.get("lastmod")  # a spec's date where the file's is not the tags'
    if as_of:
        lines.append(f"as_of = {toml_str(as_of)}")
    lines.append(f"via = {toml_str(VIA)}")
    description = " ".join(
        x for x in (" ".join(str(d.get("description") or "").split()), spec.get("description_note")) if x
    )
    if description:
        lines.append(f"description = {toml_str(description)}")
    lines += [f"category = {toml_str(pack_cat)}", f"confidence = {toml_str(pack_cf)}"]
    if spec.get("basis"):
        lines.append(f"basis = {toml_str(spec['basis'])}")
    if spec.get("caution"):
        lines.append(f"caution = {toml_str(spec['caution'])}")
    if spec.get("named_by"):
        lines.append(f"named_by = {toml_str(spec['named_by'])}")
    for (entity, cat, conf, src, note), addrs in sorted(
        groups.items(), key=lambda kv: (str(kv[0][0]).lower(), str(kv[0][3]))
    ):
        lines += ["", "[[group]]", f"entity = {toml_str(entity)}"]
        if cat != pack_cat:
            lines.append(f"category = {toml_str(cat)}")
        if conf != pack_cf:
            lines.append(f"confidence = {toml_str(conf)}")
        if src and src != source:
            lines.append(f"source = {toml_str(src)}")
        if note:
            lines.append(f"note = {toml_str(note)}")
        for key in ("listed_from", "listed_to"):
            if spec.get(key):
                lines.append(f"{key} = {toml_str(spec[key])}")
        for chain in ("bitcoin", "ethereum", "tron"):
            if addrs[chain]:
                lines.append(f"{chain} = [")
                lines += [f"    {toml_str(a)}," for a in addrs[chain]]
                lines.append("]")
    return "\n".join(lines) + "\n", count, skipped, d, dropped, unreviewed


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    gs_dir, out_dir = sys.argv[1], sys.argv[2]
    try:
        commit = subprocess.run(
            ["git", "-C", gs_dir, "log", "-1", "--format=%h %cs"],
            capture_output=True, text=True, check=True,
        ).stdout.strip()
    except Exception:
        commit = "unknown"
    rows = []
    for spec in PACKS:
        path = os.path.join(out_dir, spec["id"] + ".toml")
        text, count, skipped, d, dropped, unreviewed = convert(gs_dir, spec, pack_ethereum_addresses(path))
        if unreviewed:
            sys.exit(f"{spec['id']}: USDT/USDC tags on EVM addresses not reviewed yet, which would be "
                     f"labelled on Ethereum: {', '.join(unreviewed)}. Check each on Ethereum, then "
                     "add it to REVIEWED_TOKEN_TAGS or to the pack's drop (see the tool's notes)")
        # Checked before the pack is written: a reviewed drop is an address, matched by address.
        unmatched = sorted(set(spec.get("drop", {})) - dropped)
        if unmatched or (spec.get("skip_labels") and not skipped["skipped_labels"]):
            sys.exit(f"{spec['id']}: a reviewed skip or drop no longer matches anything "
                     f"({', '.join(unmatched) or 'skip_labels'}); review it")
        if count == 0:
            if os.path.exists(path):
                # Never left built in without its SOURCES.md row, never deleted unseen.
                sys.exit(f"{spec['id']}: no supported address left in {spec['file']}, but {path} "
                         "exists; review the tag pack, then delete the pack or keep the file out")
            print(f"skip {spec['file']}: no supported addresses")
            continue
        la.write_text(path, text)
        rows.append((spec, count, skipped, d))
        print(f"{spec['id']:<32} {count:>6}  (skipped {skipped})")

    listed = {s["file"] for s in PACKS}
    all_files = sorted(
        os.path.relpath(p, os.path.join(gs_dir, "packs"))
        for p in glob.glob(os.path.join(gs_dir, "packs", "**", "*.yaml"), recursive=True)
    )
    unreviewed = [
        f for f in all_files
        if f not in listed and not any(fnmatch.fnmatch(f, pat) for pat in EXCLUDED)
    ]
    md = [
        "## Imported from GraphSense TagPacks",
        "",
        f"Repository: {GRAPHSENSE_REPO} (MIT), commit {commit}.",
        "Each label keeps a link to its original source.",
        "",
        "| Pack | Labels | Original source | GraphSense confidence | Data licence |",
        "|---|---:|---|---|---|",
    ]
    for spec, count, skipped, d in rows:
        md.append(
            f"| `{spec['id']}` | {count} | {d.get('source') or 'per label'} | {d.get('confidence') or 'per label'} | {spec.get('licence') or 'MIT (GraphSense)'} |"
        )
    skips = [(spec, sk["skipped_labels"]) for spec, _, sk, _ in rows if sk["skipped_labels"]]
    dropped = [(spec, a, why) for spec, *_ in rows for a, why in spec.get("drop", {}).items()]
    if skips or dropped:
        md += ["", "### Corrections", "",
               "Found by checking the labelled addresses on Ethereum (2026-11-28), and those of "
               "`gs-defi-fraud-thesis` against Etherscan's own name tags (2026-12-23).", ""]
        for spec, n in skips:
            md.append(f"- `{spec['id']}`: {n} tag(s) skipped: {spec['skip_labels'][1]}.")
        for spec, a, why in dropped:
            md.append(f"- `{spec['id']}`: `{a}` dropped: {why}.")
    md += ["", "## Not imported from GraphSense, and why", "", "| Pack | Reason |", "|---|---|"]
    for pat, why in sorted(EXCLUDED.items()):
        md.append(f"| `{pat}` | {why} |")
    for f in unreviewed:
        md.append(f"| `{f}` | not yet reviewed |")
    replace_section(os.path.join(out_dir, "SOURCES.md"), "tools/import_graphsense.py", "\n".join(md))


def replace_section(path, tool, body):
    """Replace this tool's marked section of SOURCES.md; text outside the markers is
    hand-written and kept. The section is appended if the file has none yet."""
    begin = f"<!-- BEGIN generated by {tool}; edit the tool, not this section -->"
    end = f"<!-- END generated by {tool} -->"
    block = f"{begin}\n{body.rstrip()}\n{end}"
    try:
        text = open(path, encoding="utf-8").read()
    except FileNotFoundError:
        text = "# Label sources\n"
    if begin in text and end in text:
        head, rest = text.split(begin, 1)
        tail = rest.split(end, 1)[1]
        text = head + block + tail
    else:
        text = text.rstrip() + "\n\n" + block + "\n"
    la.write_text(path, text)


if __name__ == "__main__":
    main()
