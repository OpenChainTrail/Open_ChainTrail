# 0087: Address sets stored compactly

Status: Accepted (2026-12-20). Changed by ADR-0092 (2026-12-20): the compact sets are written into one data
file installed beside the program, checked against digests compiled in and memory-mapped, instead of compiled in
(points 1 and 2: the format, the search and the tests of point 5 are unchanged; the tests read the data file).

## Context

ADR-0062 built large address lists in as address sets: files of sorted fixed-width records in
`data/labels/sets`, compiled into the program as they are and searched in place by a binary search. Since
every wallet WalletExplorer names was added (ADR-0063 addenda), the 350 set files hold 39.3 million records,
326.3 MB, nearly all of the program's 357.5 MB. Every label ships built in, never as a separate download (the
owner's decision, ADR-0062 point 1), so a smaller download needs a smaller form of the same records. An
outside review suggested a more compact format.

The records are hashes, so spread almost evenly, and each set is sorted with each record once. A plain list
stores every record whole, though its first bits follow mostly from the records before it: a sorted list of
`n` such 64-bit keys needs about `64 - log2(n) + 1.44` bits a key, not 64.

What a new form must keep: every lookup answers as before; nothing is decoded into memory at start (the app
idles at about 100 MB); a lookup stays fast, since one is made for every address a trace meets, against every
set of its chain and form (267 sets of Bitcoin P2PKH addresses); the set files in the repository stay as
they are; no new dependency.

## Decision

1. **Elias-Fano over each record's first 8 bytes.** `build.rs` reads each set file and writes it in a compact
   form to the build's output folder, from where it is compiled in; the files in `data/labels/sets` are not
   changed. The first 8 bytes of each record, read as a number less the first record's, are split in two:
   their low bits, stored as they are and packed (as many as make the set smallest, about
   `log2(span / count)`), and the rest, the record's bucket, stored in unary (one bit per record and one per
   bucket). The first bit of every 256th bucket is noted, so that a search starts near its bucket. A record's
   bytes after the first 8 (12 of a 20-byte address, 24 of a 32-byte program, none of an 8-byte key) follow as
   they are, in the records' order: they are hash bytes, and once the first 8 have placed a record nothing is
   saved by coding them. The format is written by `crates/ct-labels/src/compact/encode.rs`, which `build.rs`
   includes, and read by `src/compact.rs`; it starts with a version number.
2. **Searched in place.** A lookup works out its key's bucket, finds where the bucket starts from the noted
   bucket below it, and compares the bucket's records (one or two, as a rule) by their low bits, then by their
   remaining bytes. Reading the built-in index reads each set's 32-byte header and nothing else; nothing is
   decoded or copied.
3. **The same keys.** A set that keeps the first `key_bytes` bytes of each address (ADR-0062 point 9) keeps
   all of those bytes, so the odds of a false match are unchanged: about the set's count in 2^64.
4. **The packs still describe the files.** A set's count and SHA3-256 in its pack are its file's. The build
   stops at a set file no pack names, at one whose records do not ascend each once, and at one that is not
   whole records of its pack's width; reading the index refuses a set whose count or width is not its pack's.
5. **Proved to answer alike.** The digest test decodes every built-in set from the form that ships and checks
   it against its pack's count and SHA3-256, so the shipped bytes hold the source file byte for byte. A second
   test reads every source file at test time: every record is found, the keys beside each (its last byte one up
   and one down) are answered as a binary search of the file answers them, and so are three million keys for
   each record width (8, 20 and 32 bytes), made up or near a record. Tests on sets made in the test cover an
   empty set, one record, records all in one bucket, the lowest and highest keys, every number of low bits,
   and large random sets of each width. `ct-labels` is built optimized in test builds, so these take seconds.

## Consequences

- The embedded sets are 239.4 MB instead of 326.3 MB, and the release program (`chaintrail`) 270.6 MB instead
  of 357.5 MB: about 87 MB less to install. The download shrinks by what its installer's compression did not
  already find. gzip finds little in the sorted records (309 MB) and nothing in the compact form (239 MB), so
  a download packed that way is about 70 MB smaller; LZMA, the Windows setup program's method, already finds
  most of it (xz: 250 MB against 239 MB), so that download is about 11 MB smaller.
- Lookups are faster, measured by `cargo run --release -p ct-labels --example set_lookup` on the same
  machine: a Bitcoin P2PKH address about 30 µs instead of 57 to 99 µs, P2SH about 5 µs instead of 10 to 11,
  Tron 0.7 µs instead of 1.0, Ethereum 0.3 µs instead of 0.4. A search reads a few places in a set where a
  binary search read about twenty. Addresses that all lie in one narrow range are the exception: BitMEX's
  vanity P2SH addresses took 2.7 µs and take 4.6, since binary searches for them kept to the same cached bytes.
- The peak memory of a label lookup from the command line fell from 115 to 131 MB to 94 MB, and of
  `chaintrail labels packs` from 99 MB to 91 MB: a search reads fewer pages of the sets, and nothing more is
  held at start.
- A build writes the compact sets once per build profile (about 239 MB in the target folder, a few seconds),
  and `ct-labels` has `toml` as a build dependency (already one of its dependencies) to read each set's width
  from its pack.
- Refreshing a set still adds its whole file to the repository (ADR-0062); the program grows by about
  three quarters of that.
