#!/usr/bin/env python3
"""Tests of tools/import_official.py offline: the chain-check plumbing (stubbed node answers) and
the readers of a few sources, on short excerpts written by the test in each source's shape (no
clone needed). Run: python3 -B tools/test_import_official.py"""

import os
import shutil
import sys
import json
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_official as official  # noqa: E402

ADDRESS = "0xdac17f958d2ee523a2206206994597c13d831ec7"


class NoSleep(unittest.TestCase):
    def setUp(self):
        self.sleep, self.post = official.time.sleep, official.post
        official.time.sleep = lambda _s: None

    def tearDown(self):
        official.time.sleep, official.post = self.sleep, self.post


class Codes(NoSleep):
    def test_an_entry_answered_with_an_error_is_asked_again(self):
        asked = []

        def post(_url, body):
            asked.append([x["id"] for x in body])
            if len(asked) == 1:  # a rate limit inside the batch for the second entry
                return [{"id": 0, "result": "0x6080"},
                        {"id": 1, "error": {"code": 429, "message": "slow down"}},
                        {"id": 2, "result": "0x"}]
            return [{"id": x["id"], "result": "0x60"} for x in body]

        official.post = post
        self.assertEqual(official.codes("u", ["a", "b", "c"]), ["0x6080", "0x60", "0x"])
        self.assertEqual(asked, [[0, 1, 2], [1]])

    def test_an_entry_never_answered_stops_the_run(self):
        official.post = lambda _url, body: [{"id": x["id"], "error": {"code": -32000}} for x in body]
        with self.assertRaises(SystemExit):
            official.codes("u", ["a", "b"])
        official.post = lambda _url, body: {"error": {"code": -32600, "message": "batch refused"}}
        with self.assertRaises(SystemExit):
            official.codes("u", ["a"])

    def test_a_batch_too_large_is_halved(self):
        def post(_url, body):
            if len(body) > 1:
                raise official.TooLarge()
            return [{"id": body[0]["id"], "result": "0x" + body[0]["params"][0]}]

        official.post = post
        self.assertEqual(official.codes("u", ["aa", "bb", "cc"]), ["0xaa", "0xbb", "0xcc"])


class Main(unittest.TestCase):
    """A pack the chain check refuses is never written."""

    def setUp(self):
        self.out = tempfile.mkdtemp()
        self.root = tempfile.mkdtemp()
        self.saved = (official.PACKS, official.check_chain, sys.argv)
        entry = official.Entry("Tether", "USDT token", "ethereum", ADDRESS, source="https://example.org/x")
        official.PACKS = [dict(id="test-pack", title="t", publisher="p", category="token_issuer",
                               description="d", as_of="2026-12-17", licence="l",
                               extract=lambda _src: [entry])]

    def tearDown(self):
        official.PACKS, official.check_chain, sys.argv = self.saved
        shutil.rmtree(self.out)
        shutil.rmtree(self.root)

    def run_main(self):
        sys.argv = ["import_official.py", self.root, self.out, "--only", "test-pack", "--check-chain"]
        official.main()

    def test_a_refused_check_leaves_the_out_folder_untouched(self):
        official.check_chain = lambda entries, _rpc: [f"{entries[0].address} has no contract code"]
        with self.assertRaises(SystemExit):
            self.run_main()
        self.assertEqual(os.listdir(self.out), [])

    def test_a_passed_check_writes_the_pack(self):
        official.check_chain = lambda _entries, _rpc: []
        self.run_main()
        self.assertTrue(os.path.exists(os.path.join(self.out, "test-pack.toml")))
        self.assertTrue(os.path.exists(os.path.join(self.out, "SOURCES.md")))


# Real mainnet contract addresses, used only as well-formed addresses in the excerpts.
A1 = "0x9008d19f58aabd9ed0d60971565aa8510560ab41"
A2 = "0xc92e8bdf79f0507f65a392b0ab4667716bfe0110"
A3 = "0xba12222222228d8ba445958a75a0704d566bf2c8"
A4 = "0xbbbbbbbbbb9cc5e90e3b3af64bdaf62c37eeffcb"


class FakeRepo:
    """A source checkout in memory: the reader's view of Repo."""

    def __init__(self, name, files):
        self.name, self.files, self.date = name, files, "2026-12-01"

    def read(self, path):
        return self.files[path]

    def json(self, path):
        return json.loads(self.read(path))

    def link(self, path):
        return f"https://github.com/{self.name}/blob/abc/{path}"


def source(name, files):
    repo = FakeRepo(name, files)
    return lambda wanted: repo if wanted == name else None


class Readers(unittest.TestCase):
    def test_cow_takes_the_ethereum_rows_of_its_two_contracts(self):
        table = ("| Contract | Deployments |\n|---|---|\n"
                 f"| [`GPv2Settlement`](x) | <Address chains={{[\"Ethereum\", \"Gnosis\"]}} address=\"{A1}\" /> |\n"
                 f"| [`GPv2VaultRelayer`](x) | <Address chains={{[\"Ethereum\"]}} address=\"{A2}\" /> |\n"
                 f"| [`GPv2Settlement`](x) | <Address chains={{[\"Arbitrum\"]}} address=\"{A3}\" /> |\n"
                 f"| [`GPv2AllowListAuthentication`](x) | <Address chains={{[\"Ethereum\"]}} address=\"{A4}\" /> |\n")
        src = source("cowprotocol/docs", {"docs/cow-protocol/reference/contracts/core/README.mdx": table})
        got = [(e.note, e.chain, e.address.lower()) for e in official.ex_cow(src)]
        self.assertEqual(got, [("GPv2Settlement", "ethereum", A1), ("GPv2VaultRelayer", "ethereum", A2)])

    def test_cow_stops_when_a_contract_is_gone_from_the_source(self):
        table = f"| [`GPv2Settlement`](x) | <Address chains={{[\"Ethereum\"]}} address=\"{A1}\" /> |\n"
        src = source("cowprotocol/docs", {"docs/cow-protocol/reference/contracts/core/README.mdx": table})
        with self.assertRaises(SystemExit):
            official.ex_cow(src)

    def test_curve_reads_the_routers_and_zaps_of_ethereum(self):
        data = {"ethereum": {"amm": {"router & zap": {
            "router-v1": A1, "router-v2": A2, "deposit-and-stake-zap": A3, "meta-zap-ng": A4}}}}
        src = source("CurveDocs/curve-docs", {"docs/deployments/deployment-data.json": json.dumps(data)})
        got = {e.note: e.address.lower() for e in official.ex_curve(src)}
        self.assertEqual(got["Router NG (router-v1)"], A1)
        self.assertEqual(got["MetaZap NG"], A4)
        self.assertEqual(len(got), 4)

    def test_balancer_reads_both_vaults(self):
        src = source("balancer/docs-v3", {
            "docs/concepts/governance/voting.md": f"| Contract | Address |\n| Vault | `{A3}` |\n",
            "docs/integration-guides/swapping/querying-swaps-onchain.md":
                f"IVault public constant vault = IVault({A4});",
        })
        got = [(e.note.split(";")[0], e.address.lower()) for e in official.ex_balancer(src)]
        self.assertEqual(got, [("Vault (v2", A3), ("Vault (v3", A4)])

    def test_cctp_names_both_versions_on_every_evm_chain(self):
        entries = official.ex_cctp(None)
        self.assertEqual(len(entries), 7 * len(official.EVM_CHAINS))
        # The minter and the transmitter are asked of the messenger itself.
        self.assertEqual(sum(e.check is not None for e in entries), 4 * len(official.EVM_CHAINS))
        self.assertEqual({e.entity for e in entries}, {"Circle CCTP (bridge)"})

    def test_an_address_must_be_valid_and_in_the_file_named(self):
        repo = FakeRepo("x/y", {"f.md": f"contract {A1}"})
        self.assertEqual(official.eth("E", "n", A1, repo, "f.md").address.lower(), A1)
        with self.assertRaises(SystemExit):  # not in the file
            official.eth("E", "n", A2, repo, "f.md")
        with self.assertRaises(SystemExit):  # not an address (EIP-55 checksum broken)
            official.eth("E", "n", "0x9008d19F58AAbD9eD0D60971565AA8510560ab41", repo, "f.md")

    def test_markdown_helpers(self):
        text = "# A\n| a | b |\n|---|:-:|\n| [`Name`](l) | `x` |\n# B\n| c | d |\n"
        self.assertEqual(list(official.rows(official.section(text, r"^# A", r"^# "))),
                         [["a", "b"], ["[`Name`](l)", "`x`"]])
        self.assertEqual(official.name_of("[`Name`](l)"), "Name")
        with self.assertRaises(SystemExit):
            official.section(text, r"^# C")

    def test_a_pack_lists_each_contract_once_with_its_source(self):
        out = tempfile.mkdtemp()
        try:
            repo = FakeRepo("x/y", {"f.md": f"{A1} {A1}"})
            entries = [official.eth("E", "first", A1, repo, "f.md"), official.eth("E", "again", A1, repo, "f.md")]
            spec = dict(id="t", title="T", publisher="P", category="dex", description="D", licence="L")
            counts, as_of, _ = official.write_pack(spec, entries, out)
            self.assertEqual((counts["ethereum"], as_of), (1, "2026-12-01"))
            with open(os.path.join(out, "t.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual(pack["pack"]["confidence"], "high")
            self.assertEqual(len(pack["group"]), 1)
            self.assertEqual(pack["group"][0]["source"], "https://github.com/x/y/blob/abc/f.md")
            self.assertNotIn("caution", pack["pack"])
            # A pack's caution, when its spec states one, is written for all its labels.
            official.write_pack(dict(spec, caution="Not sanctioned now."), entries, out)
            with open(os.path.join(out, "t.toml"), "rb") as f:
                self.assertEqual(tomllib.load(f)["pack"]["caution"], "Not sanctioned now.")
            tornado = [p for p in official.PACKS if p["id"] == "tornado-cash-pools"][0]
            self.assertIn("removed it from the SDN list on 2025-03-21", tornado["caution"])
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
