#!/usr/bin/env python3
"""Write the pack `exchange-incident-wallets.toml`: exchange wallets an exchange's own incident notice
points to, read with the ledger (ADR-0091).

    python3 -B tools/import_exchange_incidents.py data/labels [--eth-rpc URL[,URL…]]
                                                  [--save FILE | --from FILE]

When an exchange is robbed it often publishes, on its own site, the transactions that took the funds
out of its wallets, or the address they went to. The notice is the exchange's own word that those
funds left its wallets; the ledger says which wallets sent them. Each incident below names the notice,
what it states, the addresses it names, the transactions it prints and the window of blocks it
describes. An address the notice names that has code (a swap or settlement contract the attacker
used) is left out: many wallets pay such a contract. A wallet is labelled only where all of these hold:

- it paid the addresses the notice names at least MIN_TRANSFERS times inside that window (token
  transfers by their `Transfer` events), in transactions it sent itself (a token contract can write
  any sender into an event, and a market maker's tokens move in transactions others send), or it sent
  a transaction the notice prints;
- it had sent at least MIN_PRIOR_TXS transactions before the window began (a busy wallet before the
  incident: never one the attacker made for it) and has no code;
- no built-in pack labels it as another entity's.

The label is the project's match (`basis = "derived"`, Medium), with the notice's date as `listed_to`:
an exchange whose keys leaked retires those wallets, so a later transfer to one may not reach it. A
printed transaction hash that is not on the chain is never corrected, and is listed as left out.

--eth-rpc  Ethereum nodes that answer for old blocks (default: DEFAULT_RPCS), tried in turn
--save     keep every answer in FILE (JSON), so a run can be repeated offline
--from     answer from FILE instead of the network (the tests use tools/fixtures/exchange_incidents)

Standard library only; one request at a time, PAUSE_SECONDS apart.
"""

import glob
import json
import os
import sys
import time
import tomllib
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402

TOOL = "tools/import_exchange_incidents.py"
PACK_ID = "exchange-incident-wallets"
DEFAULT_RPCS = ("https://rpc.mevblocker.io", "https://eth-mainnet.public.blastapi.io",
                "https://cloudflare-eth.com")
USER_AGENT = "chaintrail-label-import (open-source desktop app; reads public ledger data)"
PAUSE_SECONDS = 1.5
LOG_SPAN = 500  # blocks per eth_getLogs request
TRANSFER = "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef"
# A wallet drained in an incident pays the attacker many times, one token after another; a single
# payment from a busy wallet in the same hours may be another service's withdrawal to the attacker.
MIN_TRANSFERS = 10
# Sent before the window began: an exchange's hot wallet has a long history, an address the attacker
# made for the theft has none.
MIN_PRIOR_TXS = 1000

INCIDENTS = [
    {
        "id": "kucoin-2020-09-26",
        "entity": "KuCoin",
        "chain": "ethereum",
        "date": "2020-09-26",
        "notice": "https://www.kucoin.com/announcement/en-kucoin-ceo-livestream-recap-latest-updates-about-security-incident",
        "also": "https://www.kucoin.com/blog/kucoin-security-incident-update",
        "states": ("KuCoin's notice of 2020-09-26 says that part of the bitcoin, ERC-20 and other tokens in its "
                   "hot wallets were transferred out from 02:51 (UTC+8) that day, after the hot wallets' private "
                   "keys leaked; it prints the first abnormal ETH transaction and six more, says all of them went "
                   "to one address, and says the hot wallets were discarded and re-deployed"),
        "attackers": ["0xeb31973e0febf3e3d7058234a5ebbae1ab4b8c23"],
        "transactions": [
            "0x4b738df5d7f12e3fa1cbe83b8165c542da461ef0c9255fc1a3f275259a92623b",
            "0x56fd1c3c8cc861c8abceafac7a175ccfb53bb87877750b0bfbd9581d8c52c1bc",
            "0x57e205922325104f9d132ff7cdbb7eb94bfe15049b5c71cb7328f72bc69a7122",
            "0xd2b21c8bb5c0bfafc98e86a2e924f3fe4223356748486bdccccdb8f58e16aa93",
            "0xdf1f8ce5d491728a2573591b253e2a9ec6abda723c7d984af1f6f154cd231ed9",
            "0xc3bd740534a530cfa5060daf937a24c5c90b1783550c6d9fa61daa2c1873e734",
            "0x5bf11bd22b6653870c1ba8cad69ae0691e08d9f73762a5adfc9e37f1892d9eee",
        ],
        # From the block of the first transaction the notice prints to the last block of the
        # notice's day in its own time zone (before 2020-09-26 16:00 UTC; found by bisection on the
        # blocks' timestamps, 2026-12-20).
        "window": (10933501, 10939175),
        "after": ("KuCoin said the wallets were retired that day because their keys had leaked: a transfer to "
                  "this wallet after 2020-09-26 may not have reached KuCoin."),
    },
    {
        "id": "coinex-2023-09-12",
        "entity": "CoinEx",
        "chain": "ethereum",
        "date": "2023-09-12",
        "notice": "https://announcement.coinex.com/hc/en-us/articles/19187420867348",
        # The page answers our client with a browser check; the same article is read through the help
        # centre's public interface (robots.txt does not exclude it), 2026-12-20.
        "also": "https://announcement.coinex.com/api/v2/help_center/en-us/articles/19187420867348.json",
        "states": ("CoinEx's notice of 2023-09-14 (\"Latest Progress of the Hacking Attack on Sep 12, 2023\", updated "
                   "to 2023-09-22) says that on 2023-09-12 its risk control system detected anomalous withdrawals "
                   "from several hot wallet addresses used for temporary storage of user assets, after the hot "
                   "wallet private key leaked, that 4,953 ETH among other assets were taken, and that it moved "
                   "the remaining assets out of the hacked hot wallet the same day and gave every user new "
                   "deposit addresses; it lists the suspicious addresses connected to the attack, 11 on Ethereum"),
        "attackers": [
            "0xcc1ae485b617c59a7c577c02cd07078a2bcce454",
            "0x2118e4432d668acfa347ddba0efccc6bb04db297",
            "0x483d88278cbc0c9105c4807d558e06782aeff584",
            "0x1a61df134d766f1e240fbfaee79bbecc04195f62",
            "0x8bf8cd7f001d0584f98f53a3d82ed0ba498cc3de",
            "0x40cbe7580168d52b7fec884120b31115c3f7e37e",
            "0xce013682eddefaca8c94fe56a43a04212ebe4673",
            "0xae88ac9800594b43ac25a57374a5dac3d183bbc1",
            "0x0516063942078f5a0608ea42ddb5346cb6cf1c56",
            "0xcefab204b42aa5c532ed59f3d926ada83c1158ba",
            "0x9008d19f58aabd9ed0d60971565aa8510560ab41",
        ],
        "transactions": [],
        # The notice prints no transaction: the whole day it names, in its own time zone (UTC), blocks
        # found by bisection on their timestamps (2026-12-20).
        "window": (18116544, 18123677),
        "after": ("CoinEx said the hot wallet's key had leaked and that it moved what was left out of it that day: "
                  "a transfer to this wallet after 2023-09-12 may not have reached CoinEx."),
    },
]

CAUTION = ("OpenChainTrail's match, not the exchange's list: {entity}'s own notice of its theft of {date} says "
           "funds left its wallets for the {named}, and this wallet paid {that} during the incident (read "
           "from the ledger). {after}")


class Rpc:
    """JSON-RPC over the nodes given, one request at a time; every answer kept for --save, or
    every answer taken from a saved file (--from)."""

    def __init__(self, urls=DEFAULT_RPCS, saved=None):
        self.urls, self.saved, self.answers = list(urls), saved, {}

    @staticmethod
    def key(method, params):
        return method + " " + json.dumps(params, sort_keys=True)

    def call(self, method, params):
        k = self.key(method, params)
        if self.saved is not None:
            if k not in self.saved:
                raise KeyError(f"no saved answer for {k}")
            return self.saved[k]
        last = None
        for attempt in range(2 * len(self.urls)):
            url = self.urls[attempt % len(self.urls)]
            time.sleep(PAUSE_SECONDS)
            body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
            req = urllib.request.Request(url, data=body, headers={
                "Content-Type": "application/json", "User-Agent": USER_AGENT})
            try:
                with urllib.request.urlopen(req, timeout=60) as r:
                    d = json.load(r)
            except Exception as e:  # another node is tried
                last = str(e)
                continue
            if "error" in d:
                last = d["error"]
                continue
            # A transaction a node does not know is null; another node is asked before it counts
            # as missing (some public nodes keep no index of old transactions).
            if d.get("result") is None and method == "eth_getTransactionByHash" and attempt + 1 < len(self.urls):
                last = "null"
                continue
            self.answers[k] = slim(method, d.get("result"))
            return self.answers[k]
        raise RuntimeError(f"{method} {params}: {last}")


def slim(method, result):
    """Only the fields this tool reads are kept in a saved answer."""
    if method == "eth_getLogs":
        return [{k: l[k] for k in ("address", "topics", "data", "blockNumber", "transactionHash")}
                for l in result]
    if method == "eth_getTransactionByHash" and result:
        return {k: result.get(k) for k in ("hash", "from", "to", "value", "blockNumber")}
    return result


def topic(address):
    return "0x" + "0" * 24 + address[2:].lower()


def read_incident(rpc, inc):
    """What the ledger shows for one incident: the named transactions found and missing, and per
    wallet that paid the named address in the window its transfers, prior transactions and code."""
    start, end = inc["window"]
    attackers, contracts = [], []
    for a in inc["attackers"]:
        code = rpc.call("eth_getCode", [a.lower(), hex(start - 1)])
        (contracts if code not in (None, "0x") else attackers).append(a.lower())
    named, missing = {}, []
    for h in inc["transactions"]:
        tx = rpc.call("eth_getTransactionByHash", [h])
        if tx is None:
            missing.append(h)
        else:
            named[h] = tx
    paid = {}
    for b in range(start, end + 1, LOG_SPAN):
        logs = rpc.call("eth_getLogs", [{"fromBlock": hex(b), "toBlock": hex(min(b + LOG_SPAN - 1, end)),
                                         "topics": [TRANSFER, None, [topic(a) for a in attackers]]}])
        for log in logs:
            if len(log["topics"]) != 3:
                continue  # an ERC-721 transfer carries a fourth topic
            sender = "0x" + log["topics"][1][-40:]
            p = paid.setdefault(sender, {"transfers": 0, "tokens": set(), "blocks": [], "txs": [], "to": set()})
            p["transfers"] += 1
            p["tokens"].add(log["address"].lower())
            p["blocks"].append(int(log["blockNumber"], 16))
            p["txs"].append(log["transactionHash"])
            p["to"].add("0x" + log["topics"][2][-40:])
    senders_of_named = {}
    for h, tx in named.items():
        if (tx.get("to") or "").lower() in attackers and start <= int(tx["blockNumber"], 16) <= end:
            senders_of_named.setdefault(tx["from"].lower(), []).append(h)
    wallets = {}
    for sender in sorted(set(paid) | set(senders_of_named)):
        p = paid.get(sender, {"transfers": 0, "tokens": set(), "blocks": [], "txs": [], "to": set()})
        if p["transfers"] < MIN_TRANSFERS and sender not in senders_of_named:
            continue
        # Its transfers' transactions, in order, until MIN_TRANSFERS are found sent by the wallet itself.
        own, sent_by = 0, {}
        for h in p["txs"]:
            if own >= MIN_TRANSFERS:
                break
            if h not in sent_by:
                tx = rpc.call("eth_getTransactionByHash", [h])
                sent_by[h] = (tx or {}).get("from", "").lower()
            own += sent_by[h] == sender
        before = hex(start - 1)
        prior = int(rpc.call("eth_getTransactionCount", [sender, before]), 16)
        code = rpc.call("eth_getCode", [sender, before])
        wallets[sender] = {"transfers": p["transfers"], "tokens": len(p["tokens"]), "own": own,
                           "to": sorted(p["to"] | {named[h]["to"].lower() for h in senders_of_named.get(sender, [])}),
                           "first": min(p["blocks"]) if p["blocks"] else None,
                           "last": max(p["blocks"]) if p["blocks"] else None,
                           "named": senders_of_named.get(sender, []), "prior": prior,
                           "code": code not in (None, "0x")}
    small = sorted(s for s, p in paid.items() if p["transfers"] < MIN_TRANSFERS and s not in senders_of_named)
    return {"named": named, "missing": missing, "wallets": wallets, "small": small, "attackers": attackers,
            "contracts": contracts}


def other_owners(labels_dir, entity):
    """(chain, address) -> another entity's name, from the built-in packs' groups."""
    out = {}
    for path in sorted(glob.glob(os.path.join(labels_dir, "*.toml"))):
        if os.path.basename(path) == PACK_ID + ".toml":
            continue
        with open(path, "rb") as f:
            d = tomllib.load(f)
        for g in d.get("group", []):
            name = g.get("entity", "")
            if name.lower().startswith(entity.lower()):
                continue
            for a in g.get("ethereum", []):
                out[("ethereum", a.lower())] = f"{name} ({os.path.basename(path)})"
    return out


def decide(inc, seen, others):
    """(kept, left out): kept wallets with their facts, left-out ones with the reason."""
    kept, left = [], []
    for address, w in sorted(seen["wallets"].items()):
        why = None
        if w["code"]:
            why = "has code (a contract, not a wallet the rule reads)"
        elif not w["named"] and w["own"] < MIN_TRANSFERS:
            why = (f"{w['own']} of its transfers in the window are in transactions it sent itself (fewer than "
                   f"{MIN_TRANSFERS})")
        elif w["prior"] < MIN_PRIOR_TXS:
            why = f"sent {w['prior']} transactions before the incident (fewer than {MIN_PRIOR_TXS})"
        elif (inc["chain"], address) in others:
            why = "labelled as " + others[(inc["chain"], address)]
        elif la.ethereum(address) is None:
            why = "not a valid address"
        (left if why else kept).append((address, w, why))
    return kept, left


def group_lines(inc, address, w):
    q = toml_str
    named = (f"sent {len(w['named'])} of the transactions the notice prints ({', '.join(h[:12] + '…' for h in w['named'])}) and "
             if w["named"] else "")
    many = len(inc["attackers"]) > 1
    where = "the addresses the notice names" if many else "that address"
    own = (f" (the first {MIN_TRANSFERS} read are in transactions it sent itself)"
           if not w["named"] else "")
    paid = (f"{w['transfers']} token transfers ({w['tokens']} tokens) to {where} in blocks {w['first']} to {w['last']}{own}"
            if w["transfers"] else f"no token transfer to {where} in the window")
    role = (f"hot wallet of {inc['entity']} until {inc['date']} (matched: it paid the address {inc['entity']}'s "
            "incident notice names)")
    paid_to = (f" It paid {', '.join(w['to'])}." if many else "")
    names = ("The address the notice names: " + inc["attackers"][0] if not many else
             f"The notice names {len(inc['attackers'])} addresses on {inc['chain'].capitalize()}")
    note = (f"{inc['states']}. Notice: {inc['notice']} (also {inc['also']}). Read from the ledger: this wallet "
            f"{named}made {paid}, the window being blocks {inc['window'][0]} to {inc['window'][1]}; it had sent "
            f"{w['prior']:,} transactions before the window and has no code. {names}.{paid_to}")
    return ["", "[[group]]", f"entity = {q(inc['entity'])}", f"role = {q(role)}",
            f"listed_to = {q(inc['date'])}", f"source = {q(inc['notice'])}", f"note = {q(note)}",
            f"caution = {q(caution(inc))}",
            f"{inc['chain']} = [{q(address)}]"]


def caution(inc):
    many = len(inc["attackers"]) > 1
    return CAUTION.format(entity=inc["entity"], date=inc["date"], after=inc["after"],
                          named="addresses it names" if many else "address it names",
                          that="one of them" if many else "that address")


def toml_str(s):
    return json.dumps(str(s), ensure_ascii=False)


def write(results, out_dir):
    """results: [(incident, kept)]. Returns the number of wallets written."""
    q = toml_str
    newest = max(inc["date"] for inc, _ in results)
    first = results[0][0]
    lines = [
        f"# Generated by {TOOL} (ADR-0091); edit the tool, not this file.",
        "# Exchange wallets an exchange's own incident notice points to: the notice names the transactions or the",
        "# address that took funds out of its wallets, the ledger names the wallets that paid them. Each group",
        "# names its notice and what was read.",
        "[pack]",
        f"id = {q(PACK_ID)}",
        f"title = {q('Exchange wallets an exchange named in its own incident notice, read with the ledger')}",
        f"source = {q(first['notice'])}",
        f"publisher = {q('The exchange named in each group, in its own public notice; the wallet read from the ledger by OpenChainTrail')}",
        f"licence = {q('Facts: the transactions and the address an exchange publicly names, and the ledger')}",
        f"as_of = {q(newest)}",
        f"description = {q('Wallets that paid the address an exchange named in its notice of a theft, during the hours the notice describes, each with a long history before it: by the notice, the exchange' + chr(39) + 's own wallets until that day. OpenChainTrail' + chr(39) + 's match (ADR-0091).')}",
        'category = "exchange"',
        'confidence = "medium"',
        'basis = "derived"',
        f"caution = {q('OpenChainTrail' + chr(39) + 's match, not the exchange' + chr(39) + 's list: the wallet paid the address an exchange named in its own notice of a theft. Each exchange said it stopped using such wallets after the theft.')}",
    ]
    n = 0
    for inc, kept in results:
        for address, w, _ in kept:
            lines += group_lines(inc, address, w)
            n += 1
    la.write_text(os.path.join(out_dir, PACK_ID + ".toml"), "\n".join(lines) + "\n")
    return n


def main():
    argv = sys.argv[1:]
    opts = {"--eth-rpc": None, "--save": None, "--from": None}
    args, i = [], 0
    while i < len(argv):
        if argv[i] in opts:
            opts[argv[i]] = argv[i + 1]
            i += 2
        else:
            args.append(argv[i])
            i += 1
    if len(args) != 1 or (opts["--save"] and opts["--from"]):
        sys.exit(__doc__)
    out_dir = args[0]
    saved = None
    if opts["--from"]:
        with open(opts["--from"], encoding="utf-8") as f:
            saved = json.load(f)
    rpc = Rpc(opts["--eth-rpc"].split(",") if opts["--eth-rpc"] else DEFAULT_RPCS, saved)
    results = []
    for inc in INCIDENTS:
        seen = read_incident(rpc, inc)
        kept, left = decide(inc, seen, other_owners(out_dir, inc["entity"]))
        results.append((inc, kept))
        print(f"{inc['id']}: {len(kept)} wallets kept; {len(seen['missing'])} printed transactions not on "
              f"the chain; {len(seen['small'])} senders under {MIN_TRANSFERS} transfers")
        for address in seen["contracts"]:
            print(f"  named address left out, it has code: {address}")
        for address, w, why in left:
            print(f"  left out {address}: {why}")
        for h in seen["missing"]:
            print(f"  not on the chain: {h}")
    n = write(results, out_dir)
    print(f"{PACK_ID}: {n} wallets")
    if opts["--save"]:
        with open(opts["--save"], "w", encoding="utf-8") as f:
            json.dump(rpc.answers, f, indent=0, sort_keys=True)
            f.write("\n")


if __name__ == "__main__":
    main()
