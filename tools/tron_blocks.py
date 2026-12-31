#!/usr/bin/env python3
"""Make crates/ct-providers/data/tron-blocks.bin, the list of Tron's empty slots (ADR-0179).

Tron makes at most one block in each 3-second slot. TronGrid's token lists say when a payment was
made and not in which block; with every empty slot known, the block follows from the time.

The slots come from Google's public record of the chain (BigQuery, about 1.5 GB of the free
terabyte a month a time). Save the answer of this question as a CSV file, then run this on it:

  WITH b AS (SELECT block_number AS n, UNIX_SECONDS(block_timestamp) AS t
             FROM `bigquery-public-data.goog_blockchain_tron_mainnet_us.blocks`),
  g AS (SELECT a.n AS n, a.t AS t, c.t - a.t AS gap FROM b AS a JOIN b AS c ON c.n = a.n + 1),
  l AS (SELECT MAX(n) AS n FROM g WHERE gap = 3 AND n <= (SELECT MAX(n) - 1000 FROM b))
  SELECT g.n, g.t, g.gap FROM g, l WHERE g.n <= l.n AND (g.gap != 3 OR g.n = l.n)

  python3 tools/tron_blocks.py gaps.csv crates/ct-providers/data/tron-blocks.bin

The last row, a block that is followed by 3 seconds like most, says how far the list goes.

The file: the line "TRONBLOCKS 1", then whole numbers, each written seven bits to a byte with the
lowest first (the top bit says another byte follows): the time of block 1 in seconds, the last
block covered, its time, how many gaps follow, and for each gap the blocks since the one before
and the slots left empty after that block.
"""

import csv
import sys

HEAD = b"TRONBLOCKS 1\n"
SLOT = 3


def number(n: int) -> bytes:
    """A whole number, seven bits to a byte, the lowest first."""
    if n < 0:
        raise ValueError(f"{n} is below zero")
    out = bytearray()
    while True:
        n, low = n >> 7, n & 0x7F
        out.append(low | (0x80 if n else 0))
        if not n:
            return bytes(out)


def packed(rows: list[tuple[int, int, int]]) -> bytes:
    """The file for `rows` of (block, its time, seconds until the next block)."""
    rows = sorted(set(rows))
    start = next((t + gap for n, t, gap in rows if n == 0), None)
    if start is None:
        raise ValueError("no row for block 0: when block 1 was made is not known")
    rows = [r for r in rows if r[0] > 0]
    if len({n for n, _, _ in rows}) != len(rows):
        raise ValueError("a block is listed twice")
    if not rows or rows[-1][2] != SLOT:
        raise ValueError("the last row is not a block followed by 3 seconds: how far the list goes is not known")
    body, before, empty = bytearray(), 0, 0
    for n, t, gap in rows:
        if t != start + SLOT * (n - 1 + empty):
            raise ValueError(f"block {n}: the gaps before it put it at another time than the {t} stated")
        if gap % SLOT or gap < SLOT:
            raise ValueError(f"block {n}: {gap} seconds until the next one is no whole number of slots")
        if gap == SLOT:
            if n != rows[-1][0]:
                raise ValueError(f"block {n}: no gap after it")
            break
        left = gap // SLOT - 1
        body += number(n - before) + number(left)
        before, empty = n, empty + left
    last, time, _ = rows[-1]
    return HEAD + number(start) + number(last) + number(time) + number(len(rows) - 1) + bytes(body)


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    with open(sys.argv[1], newline="", encoding="utf-8") as f:
        rows = [(int(r["n"]), int(r["t"]), int(r["gap"])) for r in csv.DictReader(f)]
    data = packed(rows)
    with open(sys.argv[2], "wb") as f:
        f.write(data)
    print(f"{len(rows)} rows, {len(data)} bytes, up to block {max(rows)[0]}")


if __name__ == "__main__":
    main()
