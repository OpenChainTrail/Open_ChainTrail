#!/usr/bin/env python3
"""Cuts the saved answers in this folder down to the fields the reader reads (see README.md).

Run it once after recording: python3 -B trim.py. A file already cut stays as it is.
"""
import json
import pathlib

ROW = ("block_timestamp", "transaction_id", "account_id", "asset_id", "amount",
       "other_account_id", "start_of_block_balance", "human_amount")
LONGEST = 300


def short(value):
    """The same record without texts no reader needs (an encrypted note of a kilobyte)."""
    if isinstance(value, dict):
        return {k: short(v) for k, v in value.items()}
    if isinstance(value, list):
        return [short(v) for v in value]
    if isinstance(value, str) and len(value) > LONGEST:
        return value[:40] + "…"
    return value


def log(text):
    for prefix in ("EVENT_JSON:", ""):
        if text.startswith(prefix + "{"):
            body = json.loads(text[len(prefix):])
            return prefix + json.dumps(short(body), ensure_ascii=False, separators=(",", ":"))
    return text[:LONGEST]


def receipt(r):
    out = {"receipt": {"receiver_id": r["receipt"]["receiver_id"]}}
    done = r.get("execution_outcome")
    if done:
        status = done["outcome"]["status"]
        out["execution_outcome"] = {"outcome": {
            "logs": [log(x) for x in done["outcome"]["logs"]],
            # Only which kind of end it was: a failure's own text is not read.
            "status": {k: "" for k in status} if isinstance(status, dict) else status,
        }}
    return out


def trim(answer):
    if "transfers" in answer:
        rows = [{k: r[k] for k in ROW if k in r} for r in answer["transfers"]]
        return {"transfers": rows, "resume_token": answer.get("resume_token")}
    return {"transactions": [
        {"transaction": {"hash": t["transaction"]["hash"]},
         "receipts": [receipt(r) for r in t["receipts"]]}
        for t in answer["transactions"]]}


def line(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def text(cut):
    """One row, or one step of a transaction, to a line."""
    if "transfers" in cut:
        rows = ",\n".join(line(r) for r in cut["transfers"])
        return '{"transfers":[\n%s\n],"resume_token":%s}\n' % (rows, line(cut["resume_token"]))
    txs = []
    for t in cut["transactions"]:
        steps = ",\n".join(line(r) for r in t["receipts"])
        txs.append('{"transaction":%s,"receipts":[\n%s\n]}' % (line(t["transaction"]), steps))
    return '{"transactions":[\n%s\n]}\n' % ",\n".join(txs)


here = pathlib.Path(__file__).parent
for path in sorted(here.glob("*-[0-9][0-9][0-9].json")):
    saved = json.loads(path.read_text())
    # A node's answer to a contract's view call has nothing to leave out.
    if "transfers" in saved or "transactions" in saved:
        path.write_text(text(trim(saved)))
