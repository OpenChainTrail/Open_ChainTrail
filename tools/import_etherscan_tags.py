#!/usr/bin/env python3
"""Regenerate `etherscan-tags.toml`: the name tags Etherscan and its sister explorers show on
wallets of exchanges and other custodial services, from an open copy of 2026 (ADR-0101 point 7).

    git clone --depth 1 https://github.com/dawsbot/eth-labels /tmp/eth-labels
    python3 -B tools/import_etherscan_tags.py /tmp/eth-labels data/labels [--date YYYY-MM-DD]
        [--check-chain [--eth-rpc URL]]   (read from an Ethereum node what the saved file lacks)

`gs-etherscan-exchanges` is GraphSense's copy of Etherscan's exchange tags of September 2022.
The repository dawsbot/eth-labels (MIT) keeps a newer copy of the explorers' label pages:
`data/csv/accounts.csv`, one row per address, chain and label page, with the name tag the
explorer shows ("Kraken 55", "Coinbase: Deposit Funder 9", "Bitget Dep: 0x…"). This tool reads
that file and nothing else: no request.

Taken, on Ethereum, Arbitrum One, OP Mainnet and Base: tags of a service that holds its
customers' funds, by the table `SERVICES` (the name in the tag, as written before a colon or a
number), and of those only the tags that name a wallet, by `WALLET_ROLE`: the bare name with or
without a number, a hot, cold or warm wallet, a multi-signature wallet, a deposit funder (the
wallet that pays the fees of deposit addresses), and "<name> Dep: <address>", a customer's
deposit address. The tag's own words are kept as the role. Not taken: a token's contract, a
deployer, a staking depositor, anything else that carries the name, every name the table does
not hold (funds, traders, protocols, exploiters), and the file's label column, which is the page
a row was read from and not always the service (Binance's deposit tags sit under another
exchange's page).

A service the table does not hold is never guessed. The run prints every such name that stands on a
wallet or a deposit address of the pages of exchanges, gambling sites and payment services (`PAGES`)
and that no other pack names, and writes it into SOURCES.md, so that whoever reads the week's labels
sees it and adds it to `SERVICES`, or to `NOT_PLACED` with the reason.

An address another built-in pack already names on that chain is left out, and the run counts how
often the tag and an exchange's own publication name the same exchange there: the measurement
behind the wallets' confidence. Deposit tags cannot be measured that way (no exchange but OKX
publishes its deposit addresses); ADR-0101 says how they were checked.

Tags on another chain's page (ADR-0103). The copy also holds the label pages of the sister
explorers of chains the app does not read (Snowscan for Avalanche, Worldscan, BscScan and
others), and they tag wallets of the same services that Etherscan's own page in the copy does
not. An account that has signed a transaction on Ethereum is held by a key, and the same key
holds the same address on every chain of this kind, so such a tag is taken for Ethereum where
the address has no tag there in the copy, every tag it carries names one service, and a node
says it has no code and a nonce of one or more on Ethereum. A contract, or an address that
never sent anything on Ethereum, is not taken: the same address can be another party's
contract there. The node's answers are kept in `tools/fixtures/etherscan_tags/
ethereum-accounts.json`, so the pack is made again without a request; `--check-chain` reads
the addresses the file lacks (batches of 20, a pause between) and adds them.

Etherscan's terms of service restrict reuse of its content; its tags are built in by the owner's
decision (ADR-0063), as facts with their source named. Basis `third_party`. Standard library only.
"""
import csv
import glob
import io
import json
import os
import re
import subprocess
import sys
import time
import tomllib

import import_official as official
import label_addresses as la

TOOL = "tools/import_etherscan_tags.py"
PACK = "etherscan-tags"
REPO = "https://github.com/dawsbot/eth-labels"
FILE = os.path.join("data", "csv", "accounts.csv")
# chainId -> (our chain, the explorer whose page shows the tag)
CHAINS = {
    "1": ("ethereum", "https://etherscan.io/address/"),
    "42161": ("arbitrum", "https://arbiscan.io/address/"),
    "10": ("optimism", "https://optimistic.etherscan.io/address/"),
    "8453": ("base", "https://basescan.org/address/"),
}
# chainId -> (the chain, the sister explorer whose page shows the tag): chains the app does not
# read. A wallet tag there is taken for Ethereum under the same-key rule (ADR-0103).
OTHER_CHAINS = {
    "43114": ("Avalanche", "Snowscan"), "480": ("World Chain", "Worldscan"), "56": ("BNB Smart Chain", "BscScan"),
    "137": ("Polygon", "Polygonscan"), "100": ("Gnosis", "Gnosisscan"), "42220": ("Celo", "Celoscan"),
    "5000": ("Mantle", "Mantlescan"), "59144": ("Linea", "Lineascan"), "81457": ("Blast", "Blastscan"),
    "80094": ("Berachain", "Berascan"),
}
ACCOUNTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures", "etherscan_tags",
                        "ethereum-accounts.json")
BATCH, PAUSE_SECONDS = 20, 1.0
E, P, S, W, G = "exchange", "payment_processor", "swap_service", "wallet_service", "gambling"
# The name in a tag (lower case) -> (the entity as the packs write it, its category). A person
# extends it: a name is added only when it is a service that holds its customers' funds.
SERVICES = {
    "allbit": ("Allbit", E), "altcointrader": ("AltCoinTrader", E), "anycoin direct": ("Anycoin Direct", E),
    "ascendex": ("AscendEX", E), "azbit": ("Azbit", E), "bgogo": ("Bgogo", E), "bigone": ("BigONE", E),
    "bilaxy": ("Bilaxy", E), "binance": ("Binance", E), "binance hot wallet": ("Binance", E),
    "bitbank": ("Bitbank", E), "bitcoin suisse": ("Bitcoin Suisse", E), "bitcoin.de": ("Bitcoin.de", E),
    "bitfinex": ("Bitfinex", E), "bitflyer": ("bitFlyer", E), "bitget": ("Bitget", E), "bithumb": ("Bithumb", E),
    "bitkan": ("Bitkan", E), "bitkub": ("Bitkub", E), "bitmart": ("BitMart", E), "bitmex": ("BitMEX", E),
    "bitstamp": ("Bitstamp", E), "bittrex": ("Bittrex", E), "bitvavo": ("Bitvavo", E), "bitvenus": ("BitVenus", E),
    "bity.com": ("Bity.com", E), "blofin": ("BloFin", E), "btc turk": ("BtcTurk", E), "btcturk": ("BtcTurk", E),
    "btse": ("BTSE", E), "bullish": ("Bullish", E), "catex exchange": ("Catex Exchange", E), "cex.io": ("CEX.IO", E),
    "cobinhood": ("Cobinhood", E), "coinbase": ("Coinbase", E), "coinbase cold": ("Coinbase", E),
    "coinbase prime": ("Coinbase Prime", E), "coinbene": ("Coinbene", E), "coincheck": ("Coincheck", E),
    "coincheck cold": ("Coincheck", E), "coindcx": ("CoinDCX", E), "coinex": ("CoinEx", E),
    "coinhako": ("Coinhako", E), "coinjar": ("Coinjar", E), "coinlist": ("CoinList", E),
    "coinmetro": ("Coinmetro", E), "coinone": ("Coinone", E), "coinsbit": ("Coinsbit", E),
    "coinspot": ("CoinSpot", E), "coinsquare": ("Coinsquare", E), "coinstore": ("Coinstore", E),
    "coinw": ("CoinW", E), "crypto.com": ("Crypto.com", E), "deribit": ("Deribit", E), "difx": ("DIFX", E),
    "digifinex": ("DigiFinex", E), "fairdesk": ("Fairdesk", E), "fastex": ("Fastex", E), "firi": ("Firi", E),
    "ftx": ("FTX", E), "ftx us": ("FTX US", E), "gate": ("Gate", E), "gate.io": ("Gate", E),
    "gemini": ("Gemini", E), "gmo coin": ("GMO Coin", E), "hashkey": ("HashKey", E), "hitbtc": ("HitBTC", E),
    "hoo.com": ("Hoo.com", E), "hotbit": ("Hotbit", E), "htx": ("Huobi (HTX)", E), "indodax": ("Indodax", E),
    "kanga exchange": ("Kanga Exchange", E), "korbit": ("Korbit", E), "kraken": ("Kraken", E),
    "kryptono": ("Kryptono", E), "kucoin": ("KuCoin", E), "latoken": ("LAToken", E), "lcx": ("LCX", E),
    "liquid": ("Liquid", E), "luno": ("Luno", E), "maskex": ("MaskEX", E), "mexc": ("MEXC", E),
    "okx": ("OKX", E), "paribu": ("Paribu", E), "phemex": ("Phemex", E), "poloniex": ("Poloniex", E),
    "quadrigacx": ("QuadrigaCX", E), "remitano": ("Remitano", E), "shakepay": ("Shakepay", E),
    "tidex": ("Tidex", E), "upbit": ("Upbit", E), "uphold": ("Uphold", E), "uphold.com": ("Uphold", E),
    "yunbi": ("Yunbi", E), "zb.com": ("ZB.com", E),
    "alphapo": ("AlphaPo", P), "b2binpay": ("B2BinPay", P), "bitpay": ("BitPay", P), "coinspaid": ("CoinsPaid", P),
    "paykassa inc.": ("Paykassa", P), "transak": ("Transak", P), "upay": ("UPay", P),
    "changenow": ("ChangeNOW", S),
    "anchorage digital": ("Anchorage Digital", W), "blockfi": ("BlockFi", W), "celsius": ("Celsius Network", W),
    "celsius network": ("Celsius Network", W), "cobo": ("Cobo", W), "copper": ("Copper", W),
    "nexo": ("Nexo", W), "paxos": ("Paxos", W), "revolut": ("Revolut", W),
    # Added with the other chains' pages (ADR-0103, 2026-12-22): names that stand there and not on Ethereum's.
    "aax": ("AAX", E), "btc markets": ("BTC Markets", E), "btc-e": ("BTC-e", E), "btcex": ("BTCEX", E),
    "beaxy": ("Beaxy", E), "bibox": ("Bibox", E), "bidesk": ("Bidesk", E), "biki": ("BiKi", E),
    "binance us": ("Binance US", E), "bingx": ("BingX", E), "bit-z": ("Bit-Z", E), "bitforex": ("BitForex", E),
    "bitci": ("Bitci", E), "bitebtc": ("BiteBTC", E), "bitopro": ("BitoPro", E), "bitpanda": ("Bitpanda", E),
    "bitrue": ("Bitrue", E), "bitso": ("Bitso", E), "bitzlato": ("Bitzlato", E),
    "blockchain.com": ("Blockchain.com", E), "bybit": ("Bybit", E), "coss": ("COSS", E),
    "cashierest": ("Cashierest", E), "coinflex": ("CoinFLEX", E), "coinfield": ("CoinField", E),
    "cointiger": ("CoinTiger", E), "coins.ph": ("Coins.ph", E), "cryptopia": ("Cryptopia", E),
    "delta exchange": ("Delta Exchange", E), "dex-trade": ("Dex-Trade", E), "etoro": ("eToro", E),
    "exmo": ("Exmo", E), "fcoin": ("FCoin", E), "gdac": ("GDAC", E), "gopax": ("GOPAX", E),
    "hashkey exchange": ("HashKey Exchange", E), "idax": ("IDAX", E), "jpex": ("JPEX", E), "kickex": ("KickEX", E),
    "kuna": ("Kuna", E), "lbank": ("LBank", E), "lmax digital": ("LMAX Digital", E),
    "lemon cash": ("Lemon Cash", E), "liqui": ("Liqui", E), "litebit": ("LiteBit", E),
    "max exchange": ("MAX Exchange", E), "maicoin": ("MaiCoin", E), "mercado bitcoin": ("Mercado Bitcoin", E),
    "mercatox": ("Mercatox", E), "nbx": ("NBX", E), "netcoins": ("Netcoins", E), "newton": ("Newton", E),
    "nobitex": ("Nobitex", E), "opnx": ("OPNX", E), "oceanex": ("OceanEx", E), "paxful": ("Paxful", E),
    "probit": ("ProBit", E), "ripio": ("Ripio", E), "robinhood": ("Robinhood", E),
    "southxchange": ("SouthXchange", E), "stex": ("Stex", E), "swissborg": ("SwissBorg", E),
    "thodex": ("Thodex", E), "tokenize xchange": ("Tokenize Xchange", E), "tokocrypto": ("Tokocrypto", E),
    "trade.io": ("Trade.io", E), "tradeogre": ("TradeOgre", E), "voyager": ("Voyager", E), "wex": ("WEX", E),
    "wazirx": ("WazirX", E), "wealthsimple": ("Wealthsimple", E), "whitebit": ("WhiteBIT", E),
    "woo x": ("Woo X", E), "xt.com": ("XT.com", E), "xeggex": ("XeggeX", E), "yobit": ("Yobit", E),
    "zipmex": ("Zipmex", E), "zonda": ("Zonda", E), "kuna.io": ("Kuna", E), "liqui.io": ("Liqui", E),
    "shapeshift": ("ShapeShift", S), "simpleswap": ("SimpleSwap", S), "fixedfloat": ("FixedFloat", S),
    "sideshift": ("Sideshift", S), "coinpayments.net": ("CoinPayments.net", P), "moonpay": ("MoonPay", P),
    "cryptomus": ("Cryptomus", P), "bitgo": ("BitGo", W), "matrixport": ("Matrixport", W),
    "zero hash": ("Zero Hash", W), "prime trust": ("Prime Trust", W), "wirex": ("Wirex", W),
    "freewallet": ("Freewallet", W), "cryptonator": ("Cryptonator", W), "youhodler": ("YouHodler", W),
    # Names of wallets on the list of most wanted ones (ADR-0168, 2026-12-28).
    "pluang": ("Pluang", E), "bitcasino": ("Bitcasino", G), "gamdom": ("Gamdom", G),
    # Every other service of the copy that holds customers' funds or takes their payments, read name
    # by name on 2026-12-28 (ADR-0103 addendum); `NOT_PLACED` says which names were left out and why.
    # A name is spelled as the other packs spell it.
    "abcc": ("ABCC", E), "abcc exchange": ("ABCC", E), "abra": ("Abra", E), "alterdice": ("AlterDice", E),
    "bitsten": ("Bitsten", E), "bitun.io": ("BitUN.io", E), "bw.com": ("BW.com", E), "c-patex": ("C-Patex", E),
    "c2cx": ("C2CX", E), "coinegg": ("CoinEgg", E), "coinport": ("CoinPort", E), "coinzix": ("Coinzix", E),
    "cryptal": ("Cryptal", E), "digital surge": ("Digital Surge", E), "emirex": ("Emirex", E),
    "finxflo": ("Finxflo", E), "flata exchange": ("Flata.Exchange", E), "flata.exchange": ("Flata.Exchange", E),
    "ggbtc.com": ("GGBTC.com", E), "graviex": ("Graviex", E), "indoex ltd": ("IndoEx LTD", E),
    "multibank group": ("MultiBank Group", E), "okcoin": ("OKCoin", E), "orionx": ("Orionx", E),
    "otcbtc": ("OTCBTC", E), "ox.fun": ("OX.FUN", E), "paybis": ("Paybis", E), "qmall": ("QMall", E),
    "reku": ("Reku", E), "steam exchange": ("Steam Exchange", E), "txbit": ("Txbit", E), "uex": ("Uex", E),
    "vindax": ("VinDAX", E), "youbank": ("YouBank", E),
    "aeroswap": ("Aeroswap", S), "exch": ("eXch", S), "exch.sc": ("eXch", S),
    "bitrefill": ("Bitrefill", P), "coinify": ("Coinify", P), "mercuryo": ("Mercuryo", P),
    "ramp network": ("Ramp Network", P), "ramp network us": ("Ramp Network", P), "simplex": ("Simplex", P),
    "bake.io": ("Bake.io", W), "ceffu": ("Ceffu", W), "chainup": ("ChainUp", W), "juno": ("Juno", W),
    "oobit": ("Oobit", W),
    "1xbet": ("1xBet", G), "betfury": ("BetFury", G), "bitcasino.io": ("Bitcasino", G), "cloudbet": ("CloudBet.com", G),
    "duelbits": ("Duelbits", G), "old duelbits": ("Duelbits", G), "rollbit": ("Rollbit", G), "roobet": ("Roobet", G),
    "stake.com": ("Stake.com", G), "tigergaming": ("TigerGaming", G), "wolf.bet": ("wolf.bet", G),
    # Other spellings of services above.
    "anchorage digital custodian": ("Anchorage Digital", W), "coincheck intermediary": ("Coincheck", E),
    "coinspaid deposit funder": ("CoinsPaid", P), "coss exchange deposit funder": ("COSS", E), "exmo.me": ("Exmo", E),
    "huobi": ("Huobi (HTX)", E), "mexc.com": ("MEXC", E), "paykassa.pro": ("Paykassa", P),
    "robinhood deprecated": ("Robinhood", E), "vindax deposit funder": ("VinDAX", E), "wex exchange": ("WEX", E),
}
# Names on the pages below that the table leaves out on purpose: a run says which other names it met there.
PAGES = {"exchange", "gambling", "payments", "sports", "otc", "hot-wallet", "cold-wallet"}
NOT_PLACED = {
    # Trading firms: their wallets are named by the project's own work, where the role says what they are.
    "falconx", "nonco",
    # The name is another's too: the protocol Biconomy, the data company Arkham, and Peatio, whose wallets
    # another pack calls BigONE.
    "arkham", "biconomy", "peatio",
    # A company's own money, a tool, a wallet app or a contract, not a service's wallet for its customers.
    "binance internal", "bitget proxy", "bithumb contract", "bitpie", "iconomi", "incognito chain", "liqui.io-pluton",
    "liqui.io-vsl-btc", "panda.btm1", "tbcc global", "tokenmarket", "woo x treasury",
    # Nobody here could say what the service is.
    "bitfex.trade", "calypso exchange", "cryptoproworld.com", "keysecure", "sotradefx", "zovix",
}
# An exchange's own list also states wallets it keeps with its custodian: both names are right there.
KEPT_WITH = {"Ceffu": "Binance"}
# What comes after the name's colon in a tag that names a wallet (its number already taken off).
WALLET_ROLE = re.compile(
    r"^(|hot wallets?|cold wallets?|warm wallet|hot|cold|cold storage|cold migration|multisig|wallet|main wallet|"
    r"withdrawals?|eth withdrawal|payout|deposits|(custody )?deposit funder|custody|custodian|custody hot wallets?|"
    r"[A-Z]{2,6} hot)$", re.IGNORECASE)
DEPOSIT = re.compile(r"^(.+?) Dep: (0x[0-9a-fA-F]{40})$")
NAMED = re.compile(r"^([^:(]+?)(?:: ([^:]*?))?(?: \d+)?$")
# Packs in which an exchange states its own wallets: what the tags are measured against.
OWN_LISTS = re.compile(r"^(ex-[a-z]+|gs-[a-z]+-reserves|court-exchange-statements|kucoin-rollup-wallets-2022)$")
SAME = {"Huobi": "Huobi (HTX)", "HTX": "Huobi (HTX)", "OKEx": "OKX", "Gate.io": "Gate"}

CAUTION = (
    "Etherscan, a block explorer (on a rollup: its sister explorer for that chain), showed this name tag by "
    "{date}, when an open copy of its label pages was made; Etherscan does not say how it knows, and the "
    "service has not confirmed the tag to this project. A tag can be out of date."
)
ELSEWHERE_CAUTION = (
    "A sister explorer of Etherscan showed this name tag on the address's page for another chain ({chains}) by "
    "{date}; Etherscan's own page for Ethereum carried no tag in the copy. On Ethereum the address is an "
    "ordinary account that has signed transactions, so one key holds it on both chains. Whose key it is, is "
    "the explorer's word: it does not say how it knows, and the service has not confirmed the tag to this "
    "project. A tag can be out of date."
)
ROLLUP_CAUTION = (
    "Etherscan or one of its sister explorers showed this name tag on the address's page for another chain "
    "(Ethereum, or the chain this pack's row for Ethereum names) by {date}; the explorer's page for this chain "
    "carried no tag in the copy. The address is an ordinary account that has signed transactions on Ethereum, "
    "so one key holds it on this chain too. Whose key it is, is the explorer's word: it does not say how it "
    "knows, and the service has not confirmed the tag to this project. A tag can be out of date."
)
ROLLUPS = ("arbitrum", "optimism", "base")
DEPOSIT_CAUTION = (
    "Etherscan, a block explorer, tags this address as a customer's deposit address at the exchange, by "
    "{date}; it does not say how it knows. The address is one customer's: a payment into it went to that "
    "customer's account at the exchange, and the exchange alone knows whose."
)


def same_service(entity, own):
    """Whether every name of `own` (what the exchanges' own lists call an address) is `entity`'s."""
    return all(e == entity or e.split(":")[0].split(" (")[0] in (entity.split(" (")[0], KEPT_WITH.get(entity))
               for e in own)


def classify(tag):
    """(entity, category, role, kind) for a tag the pack takes, else None. `role` is the tag
    without its number; `kind` is "wallet" or "deposit"."""
    tag = " ".join(str(tag).split())
    m = DEPOSIT.match(tag)
    if m:
        service = SERVICES.get(m.group(1).lower())
        return (service[0], service[1], m.group(1) + " Dep", "deposit") if service else None
    m = NAMED.match(tag)
    if not m:
        return None
    name, role = m.group(1).strip(), re.sub(r" \d+$", "", m.group(2) or "").strip()
    service = SERVICES.get(name.lower())
    if not service or not WALLET_ROLE.match(role):
        return None
    return service[0], service[1], name + (": " + role if role else ""), "wallet"


def parse(text):
    """({(chain, address): tag}, two) of the file's rows on the chains the app reads. An
    address must be a well-formed EVM address, and a deposit tag must name the address it
    stands on. The copy can hold an older tag beside the one the explorer shows now: an address
    with two tags the pack would take for different services is left out, never guessed, and
    counted in `two`."""
    tags, bad, two = {}, 0, set()
    for row in csv.DictReader(io.StringIO(text)):
        chain = CHAINS.get(str(row.get("chainId", "")).strip())
        tag = " ".join(str(row.get("nameTag") or "").split())
        if not chain or not tag or tag == "null":
            continue
        address = la.ethereum(str(row.get("address", "")).strip())
        if address is None:
            bad += 1
            continue
        address = address.lower()
        m = DEPOSIT.match(tag)
        if m and m.group(2).lower() != address:
            bad += 1
            continue
        key = (chain[0], address)
        before = tags.get(key)
        if before is None or before == tag:
            tags[key] = tag
            continue
        a, b = classify(before), classify(tag)
        if a and b and a[0] != b[0]:
            two.add(key)
        if b and not a:
            tags[key] = tag
    if bad > max(20, len(tags) * 0.01):
        raise ValueError(f"{bad} rows with a malformed address or a deposit tag of another address (format changed?)")
    for key in two:
        del tags[key]
    return tags, len(two)


def parse_elsewhere(text):
    """{address: (tag, [chain names])} of the wallet tags that stand on another chain's page
    only: the address has no row for Ethereum in the file, and every tag it carries on any
    chain is a wallet tag of one service. The tag kept is the first in the file's order."""
    on_ethereum, tags, chains, mixed = set(), {}, {}, set()
    for row in csv.DictReader(io.StringIO(text)):
        chain_id = str(row.get("chainId", "")).strip()
        tag = " ".join(str(row.get("nameTag") or "").split())
        address = la.ethereum(str(row.get("address", "")).strip())
        if address is None:
            continue
        address = address.lower()
        if chain_id == "1":
            on_ethereum.add(address)
            continue
        if not tag or tag == "null":
            continue
        c = classify(tag)
        if c is None or c[3] != "wallet":
            mixed.add(address)
            continue
        before = tags.get(address)
        if before is not None and classify(before)[0] != c[0]:
            mixed.add(address)
            continue
        tags.setdefault(address, tag)
        name = OTHER_CHAINS.get(chain_id, CHAINS.get(chain_id, (None,)))[0]
        if chain_id in OTHER_CHAINS and name not in chains.setdefault(address, []):
            chains[address].append(name)
    return {a: (tags[a], chains[a]) for a in tags
            if a not in on_ethereum and a not in mixed and chains.get(a)}


def not_in_table(text, known):
    """{name: addresses} of the wallet and deposit tags on the pages of `PAGES` whose service neither
    the table nor `NOT_PLACED` holds, for addresses no other pack names: what a person should read."""
    names = {}
    for row in csv.DictReader(io.StringIO(text)):
        tag = " ".join(str(row.get("nameTag") or "").split())
        address = str(row.get("address", "")).strip().lower()
        if row.get("label") not in PAGES or classify(tag) or any((c, address) in known for c, _ in CHAINS.values()):
            continue
        deposit, m = DEPOSIT.match(tag), NAMED.match(tag)
        if not deposit and not (m and WALLET_ROLE.match(re.sub(r" \d+$", "", m.group(2) or "").strip())):
            continue
        name = (deposit or m).group(1).strip()
        if name.lower() not in SERVICES and name.lower() not in NOT_PLACED and tag != "null":
            names.setdefault(name, set()).add(address)
    return {name: len(addresses) for name, addresses in names.items()}


def listed(names):
    """The names `not_in_table` found, the one with the most wallets first."""
    return ", ".join(f"{name} ({n})" for name, n in sorted(names.items(), key=lambda x: (-x[1], x[0].lower())))


def same_on_both(text):
    """(same, differing) over the addresses with a wallet tag on Ethereum's page and on another
    chain's: how often both name one service. `differing` holds (address, Ethereum's, other)."""
    here, there = {}, {}
    for row in csv.DictReader(io.StringIO(text)):
        chain_id = str(row.get("chainId", "")).strip()
        c = classify(" ".join(str(row.get("nameTag") or "").split()))
        address = str(row.get("address", "")).strip().lower()
        if c is None or c[3] != "wallet" or not (chain_id == "1" or chain_id in OTHER_CHAINS):
            continue
        (here if chain_id == "1" else there).setdefault(address, set()).add(c[0])
    both = sorted(set(here) & set(there))
    differing = [(a, sorted(here[a]), sorted(there[a])) for a in both if here[a] != there[a]]
    return len(both) - len(differing), differing


def read_accounts(path=ACCOUNTS):
    """{address: [has code, nonce]} as a node answered for Ethereum, from the saved file."""
    if not os.path.exists(path):
        return {}
    with open(path, encoding="utf-8") as f:
        return {a.lower(): v for a, v in json.load(f)["accounts"].items()}


def check_chain(addresses, accounts, url, path=ACCOUNTS, pause=PAUSE_SECONDS, post=None):
    """Ask the node for the code and the nonce of every address the saved answers lack, and
    save after each batch (a stopped run carries on). An answer that is not a hex string stops
    the run: nothing is guessed."""
    post = post or official.post
    missing = sorted(a for a in addresses if a not in accounts)
    for i in range(0, len(missing), BATCH):
        part = missing[i:i + BATCH]
        body = []
        for n, a in enumerate(part):
            body.append({"jsonrpc": "2.0", "id": 2 * n, "method": "eth_getCode", "params": [a, "latest"]})
            body.append({"jsonrpc": "2.0", "id": 2 * n + 1, "method": "eth_getTransactionCount",
                         "params": [a, "latest"]})
        answers = {r.get("id"): r.get("result") for r in post(url, body)}
        for n, a in enumerate(part):
            code, nonce = answers.get(2 * n), answers.get(2 * n + 1)
            if not (isinstance(code, str) and code.startswith("0x") and isinstance(nonce, str)
                    and re.match(r"^0x[0-9a-f]+$", nonce)):
                sys.exit(f"the node gave no code or nonce for {a}: stopped, {len(accounts)} answers kept")
            accounts[a] = [code != "0x", int(nonce, 16)]
        la.write_text(path, json.dumps({"chain": "ethereum", "accounts": dict(sorted(accounts.items()))},
                                       indent=0) + "\n")
        time.sleep(pause)
    return accounts


def select_elsewhere(elsewhere, accounts, known):
    """The other-chain tags the pack takes for Ethereum, and the counts the run reports.

    Returns (groups, report): groups as `select` gives them with kind "elsewhere" and the
    chains' names in the key; report with `taken`, `contract`, `unused` (no code, nonce 0),
    `unread` (no saved answer), `elsewhere` (another pack names the address on Ethereum) and
    `agree`/`differ` against the exchanges' own lists, measured before anything is left out."""
    groups, report = {}, {"taken": 0, "contract": 0, "unused": 0, "unread": 0, "elsewhere": 0,
                          "agree": 0, "differ": []}
    for address in sorted(elsewhere):
        tag, chains = elsewhere[address]
        entity, category, role, _ = classify(tag)
        key = ("ethereum", address)
        own = [(p, SAME.get(e, e)) for p, e in known.get(key, []) if OWN_LISTS.match(p)]
        if own:
            if same_service(entity, [e for _p, e in own]):
                report["agree"] += 1
            else:
                report["differ"].append((address, tag, own))
        if key in known:
            report["elsewhere"] += 1
            continue
        answer = accounts.get(address)
        if answer is None:
            report["unread"] += 1
        elif answer[0]:
            report["contract"] += 1
        elif answer[1] < 1:
            report["unused"] += 1
        else:
            report["taken"] += 1
            groups.setdefault((entity, category, role, "elsewhere", tuple(sorted(chains))), {}) \
                .setdefault("ethereum", []).append(address)
    return groups, report


def select_rollups(groups, other_groups, tags, accounts, known):
    """The wallets of Ethereum carried to Arbitrum One, OP Mainnet and Base (ADR-0103 addendum).

    Every wallet the pack takes on Ethereum, by Etherscan's own tag or by another chain's page,
    that a node says is an account that has signed there (no code, a nonce of one or more), on
    each rollup where the copy holds no tag for the address and no other pack names it. Returns
    (groups, report): groups with kind "rollup"; report with `taken` (addresses), `agree` and
    `differ` (wallets the copy tags on Ethereum and on a rollup, by whether both name one service)
    and `own_agree`, `own_differ` (carried names on addresses an exchange lists itself on that
    rollup in a pack that does not also list them on Ethereum)."""
    out, taken, agree, differ, own_agree, own_differ = {}, set(), 0, [], 0, []
    for key, by_chain in list(groups.items()) + list(other_groups.items()):
        entity, category, role, kind = key[:4]
        if kind not in ("wallet", "elsewhere"):
            continue
        for address in by_chain.get("ethereum", []):
            answer = accounts.get(address)
            if answer is None or answer[0] or answer[1] < 1:
                continue
            for chain in ROLLUPS:
                own = [SAME.get(e, e) for p, e in known.get((chain, address), []) if OWN_LISTS.match(p)]
                if own and same_service(entity, own):
                    own_agree += 1
                elif own:
                    own_differ.append((chain, address, entity, own))
                if (chain, address) in tags or (chain, address) in known:
                    continue
                out.setdefault((entity, category, role, "rollup"), {}).setdefault(chain, []).append(address)
                taken.add(address)
    for (chain, address), tag in sorted(tags.items()):
        here, there = classify(tags.get(("ethereum", address), "")), classify(tag)
        if chain in ROLLUPS and here and there and here[3] == there[3] == "wallet":
            if here[0] == there[0]:
                agree += 1
            else:
                differ.append((chain, address, tags[("ethereum", address)], tag))
    return out, {"taken": len(taken), "agree": agree, "differ": differ,
                 "own_agree": own_agree, "own_differ": own_differ}


def other_packs(out_dir):
    """{(chain, address): [(pack id, entity)]} of every other pack's lists in the folder."""
    known = {}
    chains = [c for c, _ in CHAINS.values()]
    for path in sorted(glob.glob(os.path.join(out_dir, "*.toml"))):
        with open(path, "rb") as f:
            d = tomllib.load(f)
        if d["pack"]["id"] == PACK:
            continue
        for g in d.get("group", []):
            for chain in chains:
                for a in g.get(chain, []):
                    known.setdefault((chain, a.lower()), []).append((d["pack"]["id"], g.get("entity", "")))
    return known


def select(tags, known):
    """What the pack takes, and the counts the run reports.

    Returns (groups, report). groups: {(entity, category, role, kind): {chain: [addresses]}}.
    report: `agree` and `differ` (wallet tags on addresses an exchange lists itself, by whether
    both name the same exchange; `differ` holds the cases), `elsewhere` (left out: another pack
    names the address), `wallets`, `deposits` (addresses taken) and `not_taken`."""
    groups, agree, differ, elsewhere, not_taken = {}, 0, [], 0, 0
    for key in sorted(tags):
        chain, address = key
        c = classify(tags[key])
        if c is None:
            not_taken += 1
            continue
        own = [(p, SAME.get(e, e)) for p, e in known.get(key, []) if OWN_LISTS.match(p)]
        if own and c[3] == "wallet":
            if same_service(c[0], [e for _p, e in own]):
                agree += 1
            else:
                differ.append((chain, address, tags[key], own))
        if key in known:
            elsewhere += 1
            continue
        groups.setdefault(c, {}).setdefault(chain, []).append(address)
    count = lambda kind: sum(len(a) for g, by in groups.items() if g[3] == kind for a in by.values())  # noqa: E731
    return groups, {"agree": agree, "differ": differ, "elsewhere": elsewhere, "not_taken": not_taken,
                    "wallets": count("wallet"), "deposits": count("deposit")}


def write(groups, report, as_of, out_dir, deposit_confidence="medium", other=None, unknown=None):
    """`other`: (groups, report, same, differing) of the other-chain tags, or None. `unknown`: what
    `not_in_table` found, said in SOURCES.md so that whoever reads the change sees it."""
    q = official.toml_str
    measured = report["agree"] + len(report["differ"])
    caution = CAUTION.format(date=as_of)
    elsewhere_words, elsewhere_source = "", []
    if other:
        _, r, same, differing = other[:4]
        rollups = other[5] if len(other) > 5 else None
        elsewhere_words = (
            f" On Ethereum, {r['taken']} more wallets carry the tag a sister explorer shows on the address's page "
            "for another chain: ordinary accounts that have signed on Ethereum, so held by the same key. Where "
            f"both pages tag a wallet they name the same service in {same} of {same + len(differing)} cases, and "
            f"where an exchange lists such an address itself, the same exchange in {r['agree']} of "
            f"{r['agree'] + len(r['differ'])}.")
        if rollups:
            elsewhere_words += (
                f" {rollups['taken']} of the wallets taken on Ethereum are accounts that have signed there and are "
                "named on Arbitrum One, OP Mainnet and Base as well, as the same key's; wallets the copy tags on "
                f"Ethereum and on a rollup carry the same service in {rollups['agree']} of "
                f"{rollups['agree'] + len(rollups['differ'])} cases, and where an exchange lists such an address "
                f"itself on a rollup, the same exchange in {rollups['own_agree']} of "
                f"{rollups['own_agree'] + len(rollups['own_differ'])}.")
        elsewhere_source = [
            "",
            f"Tags on another chain's page (ADR-0103): {r['taken']} wallets on Ethereum, each an account with no code",
            "and a nonce of one or more there (the node's answers in `tools/fixtures/etherscan_tags/",
            f"ethereum-accounts.json`). Not taken: {r['contract']} contracts, {r['unused']} that never sent anything on",
            f"Ethereum, {r['elsewhere']} another pack names, {r['unread']} without a saved answer. Both pages name the",
            f"same service in {same} of {same + len(differing)} wallets tagged on both; an exchange's own list names the",
            f"same exchange in {r['agree']} of {r['agree'] + len(r['differ'])}.",
        ] + ([
            f"Carried to the rollups (ADR-0103 addendum): {rollups['taken']} wallets taken on Ethereum that are accounts",
            "which have signed there, on each of Arbitrum One, OP Mainnet and Base where the copy holds no tag for the",
            f"address and no other pack names it. Tagged on Ethereum and on a rollup: the same service in {rollups['agree']}",
            f"of {rollups['agree'] + len(rollups['differ'])}.",
        ] if rollups else [])
    lines = [
        f"# Generated by {TOOL} from an open copy of Etherscan's name tags; do not edit.",
        "[pack]",
        f"id = {q(PACK)}",
        f"title = {q('Etherscan: name tags of exchange and service wallets (2026 copy)')}",
        f"source = {q('https://etherscan.io/labelcloud')}",
        f"publisher = {q('Etherscan')}",
        "licence = " + q(
            "MIT (the copy, dawsbot/eth-labels); the tags are Etherscan's, whose terms of service restrict reuse "
            "of its content (built in by the owner's decision, ADR-0063, ADR-0101)"),
        f"as_of = {q(as_of)}",
        f"via = {q('eth-labels (MIT licence), ' + REPO)}",
        "description = " + q(
            "The name tag Etherscan (and Arbiscan, Optimistic Etherscan and Basescan) shows on wallets of "
            "exchanges, payment processors and custodians, and on customers' deposit addresses at exchanges, as "
            f"an open copy of its label pages held them on {as_of}. Only tags that name a wallet are taken. Where "
            f"an exchange also publishes the address itself, the tag named the same exchange in {report['agree']} "
            f"of {measured} cases; those addresses are left to the exchange's own pack." + elsewhere_words),
        'category = "exchange"',
        'confidence = "medium"',
        'basis = "third_party"',
        f"caution = {q(caution)}",
    ]
    every = dict(groups)
    every.update(other[0] if other else {})
    every.update(other[4] if other and len(other) > 4 else {})
    for key, by_chain in sorted(every.items(), key=lambda kv: (kv[0][0].lower(), kv[0][3], kv[0][2].lower())):
        entity, category, role, kind = key[:4]
        lines += ["", "[[group]]", f"entity = {q(entity)}"]
        if category != "exchange":
            lines.append(f"category = {q(category)}")
        if kind == "deposit":
            if deposit_confidence != "medium":
                lines.append(f"confidence = {q(deposit_confidence)}")
            lines += [f"role = {q('deposit address of a customer, tagged ' + chr(34) + role + ': <address>' + chr(34) + ' by Etherscan')}",
                      f"caution = {q(DEPOSIT_CAUTION.format(date=as_of))}"]
        elif kind == "elsewhere":
            chains = " and ".join(key[4])
            lines += [f"role = {q('tagged ' + chr(34) + role + chr(34) + ' on its page for ' + chains + ' by Etherscan' + chr(39) + 's sister explorer' + ('s' if len(key[4]) > 1 else '') + '; the same key holds it on Ethereum')}",
                      f"caution = {q(ELSEWHERE_CAUTION.format(chains=chains, date=as_of))}"]
        elif kind == "rollup":
            lines += [f"role = {q('the same key as the account tagged ' + chr(34) + role + chr(34) + ' on its page for another chain by Etherscan or a sister explorer')}",
                      f"caution = {q(ROLLUP_CAUTION.format(date=as_of))}"]
        else:
            lines.append(f"role = {q('tagged ' + chr(34) + role + chr(34) + ' by Etherscan')}")
        for chain, _ in CHAINS.values():
            if by_chain.get(chain):
                lines.append(f"{chain} = [")
                lines += [f"    {q(a)}," for a in sorted(by_chain[chain])]
                lines.append("]")
    la.write_text(os.path.join(out_dir, PACK + ".toml"), "\n".join(lines) + "\n")
    services = len({g[0] for g in groups})
    body = "\n".join([
        "## Etherscan's name tags of exchange and service wallets (2026 copy)",
        "",
        f"`{PACK}.toml`, written by `{TOOL}` (ADR-0101) from `data/csv/accounts.csv` of",
        f"{REPO} (MIT), an open copy of the label pages of Etherscan and its sister explorers. Only tags",
        "that name a wallet of a service holding customers' funds are taken, by two tables in the tool; an",
        "address another pack names is left out. Third party, with a caution. Etherscan's terms restrict reuse",
        "of its content: built in by the owner's decision (ADR-0063).",
        "",
        f"As of {as_of}: {report['wallets']} wallets and {report['deposits']} customers' deposit addresses of",
        f"{services} services. Tagged wallets an exchange also lists itself: {measured}, the same exchange named in",
        f"{report['agree']}. Left out: {report['elsewhere']} another pack names.",
    ] + elsewhere_source + ([
        "",
        f"Services with wallet tags the tool's table does not hold yet, for a person to read: {listed(unknown)}.",
    ] if unknown else []))
    official.replace_section(os.path.join(out_dir, "SOURCES.md"), TOOL, body)


def copy_date(clone):
    """The day the copy's file last changed, from the clone's history."""
    out = subprocess.run(["git", "-C", clone, "log", "-1", "--format=%cs", "--", FILE],
                         capture_output=True, text=True, check=False).stdout.strip()
    if not re.match(r"^\d{4}-\d{2}-\d{2}$", out):
        sys.exit("the clone's history does not date the file: give --date YYYY-MM-DD")
    return out


def main():
    argv = sys.argv[1:]

    def option(name):
        if name in argv:
            i = argv.index(name)
            value = argv[i + 1] if i + 1 < len(argv) else sys.exit(__doc__)
            del argv[i:i + 2]
            return value
        return None

    as_of, deposits = option("--date"), option("--deposits") or "medium"
    url = option("--eth-rpc") or official.ETH_RPC
    check = "--check-chain" in argv
    if check:
        argv.remove("--check-chain")
    if len(argv) != 2 or deposits not in ("low", "medium"):
        sys.exit(__doc__)
    clone, out_dir = argv
    with open(os.path.join(clone, FILE), encoding="utf-8") as f:
        text = f.read()
    tags, two = parse(text)
    known = other_packs(out_dir)
    groups, report = select(tags, known)
    if report["wallets"] < 100:
        sys.exit(f"only {report['wallets']} wallets taken (format changed?): nothing written")
    elsewhere, accounts = parse_elsewhere(text), read_accounts()
    wallets = [a for key, by in groups.items() if key[3] == "wallet" for a in by.get("ethereum", [])]
    if check:
        check_chain(list(elsewhere) + wallets, accounts, url)
    other_groups, other_report = select_elsewhere(elsewhere, accounts, known)
    rollup_groups, rollup_report = select_rollups(groups, other_groups, tags, accounts, known)
    same, differing = same_on_both(text)
    if same < 20 * len(differing):
        sys.exit(f"wallets tagged on both pages name the same service in only {same} of "
                 f"{same + len(differing)}: nothing written")
    unknown = not_in_table(text, known)
    write(groups, report, as_of or copy_date(clone), out_dir, deposits,
          (other_groups, other_report, same, differing, rollup_groups, rollup_report), unknown)
    if unknown:
        print(f"services the table does not hold yet: {listed(unknown)}")
    print(f"rollups: {rollup_report['taken']} wallets of Ethereum carried to Arbitrum One, OP Mainnet and Base; tagged on "
          f"Ethereum and on a rollup: the same service in {rollup_report['agree']} of "
          f"{rollup_report['agree'] + len(rollup_report['differ'])}; an exchange's own list for the rollup: the same "
          f"exchange in {rollup_report['own_agree']} of {rollup_report['own_agree'] + len(rollup_report['own_differ'])}")
    for chain, address, here, there in rollup_report["differ"]:
        print(f"  differs: {address}: {here!r} on Ethereum, {there!r} on {chain}")
    print(f"other chains' pages: {other_report['taken']} wallets taken for Ethereum; both pages agree in {same} of "
          f"{same + len(differing)}, exchanges' own lists in {other_report['agree']} of "
          f"{other_report['agree'] + len(other_report['differ'])}; not taken: {other_report['contract']} contracts, "
          f"{other_report['unused']} never used on Ethereum, {other_report['elsewhere']} another pack names, "
          f"{other_report['unread']} not read (--check-chain reads them)")
    for address, tag, own in other_report["differ"]:
        print(f"  differs: {address}: {tag!r} on another chain's page against {own}")
    measured = report["agree"] + len(report["differ"])
    print(f"{PACK}: {report['wallets']} wallets and {report['deposits']} deposit addresses of "
          f"{len({g[0] for g in groups})} services; {report['agree']} of {measured} wallet tags agree with an "
          f"exchange's own list; left out: {report['elsewhere']} another pack names, {two} with tags of two services")
    for chain, address, tag, own in report["differ"]:
        print(f"  differs: {address} on {chain}: {tag!r} against {own}")


if __name__ == "__main__":
    main()
