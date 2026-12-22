#!/usr/bin/env python3
"""A small, paced look at public Electrum servers: can they serve what a Bitcoin facts check
reads (raw transactions, Merkle proofs, headers, an address's history), and how fast.

One connection per server, one request at a time, a pause between requests. Reads only public
chain data about one well-known transaction; sends nothing else.
"""
import hashlib, json, socket, ssl, sys, time, urllib.request

LIST = "https://raw.githubusercontent.com/spesmilo/electrum/master/electrum/chains/servers.json"
# The first transaction ever paid to another person (block 170), and its block.
TXID = "f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16"
HEIGHT = 170
FALLBACK = ["electrum.blockstream.info", "electrum.emzy.de", "bitcoin.aranguren.org", "electrum.bitaroo.net", "fulcrum.sethforprivacy.com", "electrum.acinq.co", "blockstream.info"]
PAUSE = 0.25
MAX_SERVERS = 6
READS = 40


class Server:
    def __init__(self, host, port):
        ctx = ssl.create_default_context()
        ctx.check_hostname = False          # most public servers use self-signed certificates,
        ctx.verify_mode = ssl.CERT_NONE     # as wallets expect; every answer is proved by its hash
        raw = socket.create_connection((host, port), timeout=15)
        self.s = ctx.wrap_socket(raw, server_hostname=host)
        self.s.settimeout(30)
        self.buf = b""
        self.n = 0

    def call(self, method, *params):
        self.n += 1
        self.s.sendall((json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": list(params)}) + "\n").encode())
        while True:
            while b"\n" not in self.buf:
                got = self.s.recv(65536)
                if not got:
                    raise IOError("closed")
                self.buf += got
            line, self.buf = self.buf.split(b"\n", 1)
            msg = json.loads(line)
            if msg.get("id") == self.n:
                if msg.get("error"):
                    raise IOError(str(msg["error"])[:120])
                return msg["result"]


def dsha(b):
    return hashlib.sha256(hashlib.sha256(b).digest()).digest()


def inputs_of(raw):
    """Previous transaction ids of a raw transaction (enough parsing for that)."""
    p = 4
    if raw[p] == 0 and raw[p + 1] != 0:
        p += 2
    def varint(p):
        v = raw[p]
        if v < 0xfd: return v, p + 1
        if v == 0xfd: return int.from_bytes(raw[p+1:p+3], "little"), p + 3
        if v == 0xfe: return int.from_bytes(raw[p+1:p+5], "little"), p + 5
        return int.from_bytes(raw[p+1:p+9], "little"), p + 9
    n, p = varint(p)
    out = []
    for _ in range(n):
        out.append(raw[p:p+32][::-1].hex()); p += 36
        ln, p = varint(p); p += ln + 4
    return out


def main():
    servers = None
    for url in (LIST, LIST.replace("/chains/", "/"), LIST.replace("/electrum/chains/", "/lib/")):
        try:
            servers = json.load(urllib.request.urlopen(url, timeout=30)); break
        except Exception as e:
            print("server list not read:", e)
    if servers is None:
        servers = {h: {"s": "50002"} for h in FALLBACK}
    names = sorted(h for h, v in servers.items() if not h.endswith(".onion") and v.get("s"))
    print(len(names), "public servers with TLS in the wallet's list")
    done = 0
    for host in names:
        if done >= MAX_SERVERS: break
        port = int(servers[host]["s"])
        try:
            t = time.time(); sv = Server(host, port)
            ver = sv.call("server.version", "chaintrail-probe", "1.4")
            print(f"\n== server {done+1} port {port}: {ver[0][:40]} (connect {time.time()-t:.2f}s)")
        except Exception as e:
            print(f"-- a server did not answer: {str(e)[:80]}"); continue
        done += 1
        try:
            t = time.time(); raw = bytes.fromhex(sv.call("blockchain.transaction.get", TXID))
            print(f"raw tx: {len(raw)} bytes, hash ok: {dsha(raw)[::-1].hex() == TXID}, {time.time()-t:.2f}s")
            time.sleep(PAUSE); t = time.time(); m = sv.call("blockchain.transaction.get_merkle", TXID, HEIGHT)
            print(f"merkle proof: {len(m['merkle'])} hashes at height {m['block_height']}, {time.time()-t:.2f}s")
            time.sleep(PAUSE); t = time.time(); h = bytes.fromhex(sv.call("blockchain.block.header", HEIGHT))
            print(f"header: {len(h)} bytes, {time.time()-t:.2f}s")
            # the paying script's history (the address paid in that transaction: a pay-to-key output)
            out_script = bytes.fromhex("4104ae1a62fe09c5f51b13905f07f06b99a2f7159b2225f374cd378d71302fa28414e7aab37397f554a7df5f142c21c1b7303b8a0626f1baded5c72a704f7e6cd84cac")
            sh = hashlib.sha256(out_script).digest()[::-1].hex()
            time.sleep(PAUSE); t = time.time(); hist = sv.call("blockchain.scripthash.get_history", sh)
            print(f"history of that script: {len(hist)} rows, {time.time()-t:.2f}s")
            # a run of raw reads, one after another, paced: a recent block's transactions' inputs
            time.sleep(PAUSE); tip = sv.call("blockchain.headers.subscribe")["height"]
            time.sleep(PAUSE); first = sv.call("blockchain.transaction.id_from_pos", tip - 10, 1)
            time.sleep(PAUSE); cur = bytes.fromhex(sv.call("blockchain.transaction.get", first))
            todo = inputs_of(cur); times = []; seen = 0
            while todo and seen < READS:
                txid = todo.pop(0)
                if txid == "00" * 32: continue
                time.sleep(PAUSE); t = time.time(); raw = bytes.fromhex(sv.call("blockchain.transaction.get", txid)); times.append(time.time() - t)
                seen += 1
                if dsha_txid(raw) != txid: print("hash mismatch"); break
                if len(todo) < 5: todo += inputs_of(raw)
            if times:
                times.sort()
                print(f"{len(times)} raw reads one after another: median {times[len(times)//2]*1000:.0f} ms, slowest {times[-1]*1000:.0f} ms, total {sum(times):.1f}s (pauses not counted)")
        except Exception as e:
            print(f"stopped at this server: {str(e)[:120]}")
        try: sv.s.close()
        except Exception: pass
    return 0


def dsha_txid(raw):
    """txid of raw bytes: witness data removed first."""
    if raw[4] == 0 and raw[5] != 0:
        # strip marker, flag and witnesses
        p = 6
        def varint(p):
            v = raw[p]
            if v < 0xfd: return v, p + 1
            if v == 0xfd: return int.from_bytes(raw[p+1:p+3], "little"), p + 3
            if v == 0xfe: return int.from_bytes(raw[p+1:p+5], "little"), p + 5
            return int.from_bytes(raw[p+1:p+9], "little"), p + 9
        start = p
        n_in, p = varint(p)
        for _ in range(n_in):
            p += 36; ln, p = varint(p); p += ln + 4
        n_out, p = varint(p)
        for _ in range(n_out):
            p += 8; ln, p = varint(p); p += ln
        body = raw[start:p]
        return dsha(raw[:4] + body + raw[-4:])[::-1].hex()
    return dsha(raw)[::-1].hex()


if __name__ == "__main__":
    sys.exit(main())
