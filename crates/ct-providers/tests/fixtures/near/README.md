# Saved answers of NEAR's ledger

Real answers of FastNEAR's index of NEAR's public ledger (`transfers.main.fastnear.com`,
`tx.main.fastnear.com`) and of its public node (`rpc.mainnet.fastnear.com`, set `waiting`), read
without a key on 24 December 2026 for the tests of `crates/ct-providers/src/near.rs` (ADR-0125).
One set per payment into NEAR Intents: `<set>.index.json` names the file that answers each request.

The answers are cut down to the fields the reader reads: a transaction's arguments, signatures
and proofs, a refund address kept in an encrypted note, and the texts of failures are left out.
After recording a new set (`CT_RECORD_FIXTURES=1 cargo test -p ct-providers --lib <test>`, one test
by its own name: a wider filter records what other tests ask too), run `python3 -B trim.py` in this
folder.
