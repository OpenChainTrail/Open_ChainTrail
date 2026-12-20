# 0092: The address sets in one data file installed with the program

Status: Accepted (2026-12-20)

## Context

ADR-0062 built every large address list in, and ADR-0087 stored them compactly: 350 sets, 239.4 MB in their
compact form, compiled into every program that links `ct-labels` with `include_bytes!`. Every test program and
example that uses the labels therefore carried 250 to 300 MB, the release `chaintrail` was 270.6 MB, the
`ct-labels` library file 498 MB, and a workspace test build filled 6.9 GB. An outside engineering review
suggested shipping the sets as one data file next to the program, memory-mapped, with its digest checked at
start.

What must hold: every label still ships with the program, never as a separate or optional download (the
owner's rule, ADR-0062 point 1); labels give exactly the answers they gave; the app does not hold the sets in
memory (it idles at about 100 MB); a missing or changed file is said plainly and never labels an address; start
stays fast; the files in `data/labels/sets`, their counts and digests do not change.

## Decision

1. **One data file, made at build time.** `crates/ct-labels/build.rs` encodes every set file as before
   (ADR-0087) and writes them, in the order of their names, into `chaintrail-address-sets.bin` in the build's
   output folder. The file starts with a small index (`CTAS`, a version, the number of sets, then each set's
   name, offset and length); the sets follow one after another, so the head and the sets tile the file
   (`src/compact/file.rs`, shared by the build script and the program). An unchanged file is not rewritten,
   and a changed one is written aside and renamed into place, so a program that has the old one mapped keeps
   reading the old one. The packs' TOML text stays compiled in.
2. **What is compiled in instead.** The file's length and SHA-256, the SHA-256 of its head and of every set,
   and where each set lies (`builtin_sets.rs` in the output folder, read by `src/sets_file.rs`). SHA-256 (the
   `sha2` crate, already in the workspace), not SHA3: processors have instructions for it (SHA-NI on x86, the
   ARMv8 crypto extensions), so the check reads at about 1.1 GB/s a core here, against 0.5 GB/s for SHA3. The
   packs' SHA3-256 of each source file is unchanged and still pins the records.
3. **Where the program finds it, in order:** a folder the program names
   (`ct_labels::set_sets_folder`: the desktop app names its Tauri resource folder, worked out from the app's
   own package information before it starts its service); the program's own folder; the build's output folder,
   whose path is compiled in (tests, examples and `cargo run`, which use the file where it was made, without a
   copy). The first that exists is used; another place is not tried after a file that fails its check. None
   found is an error naming every place looked in and saying to reinstall ChainTrail.
   - **Desktop installers.** `tauri.conf.json` lists the file among the bundle's resources, from
     `app/src-tauri/gen/address-sets/` (git-ignored), where the shell's build script links it (or copies it
     where a link cannot be made) from ct-labels' output folder: ct-labels declares `links = "ct_labels"`, so
     the shell's build script, which names ct-labels directly, gets the path as `DEP_CT_LABELS_SETS_FILE`.
     Tauri then puts it beside the program in the Windows installers (MSI and NSIS), in
     `ChainTrail.app/Contents/Resources` (macOS app and DMG), in `/usr/lib/ChainTrail` (.deb, .rpm) and in the
     AppImage's `usr/lib/ChainTrail`; Tauri's own build copies it beside the program for `cargo run` of the
     shell. `release.yml` and `test-build.yml` check after the build that the file is beside the program, in
     the .deb and in the macOS app; CI's Linux installer build checks the .deb.
   - **The `chaintrail` command line**, `serve` included, finds the file beside itself or in the folder it was
     built in. The workflows publish no command-line archive; a copy of the program elsewhere needs the file
     beside it.
4. **Trust: checked before use, at start, alongside the packs.** The first read of the built-in labels opens
   the file and checks its length, then the SHA-256 of its head and of every set against the digests compiled
   in. The sets are shared among up to eight threads by size and read with plain positional reads, not through
   the map, so the check adds nothing to the memory the program holds. It runs on other threads while the
   packs' TOML is parsed, which takes about as long. Only then is any set read from the map; the index the file
   holds must also name the sets the program was built with. A file of another length, a byte changed anywhere,
   or another index is refused with words that name the part that differs and say to reinstall ChainTrail; the
   index is not built, so the app shows its could-not-start message and the command line stops with the error.
   Measured on the machine of ADR-0087 (4 cores, SHA-NI): the check alone 42 to 44 ms with 4 cores, 108 ms with
   2, 220 ms with 1, and 158 to 168 ms from a cold disk cache; the built-in index ready in 224 to 269 ms with
   4 cores as before (223 to 244 ms), 283 ms with 2 and 444 ms with 1.
   Not chosen: checking each set on its first use, or in the background. Both start faster on one core, but a
   label lookup cannot fail, so a set found changed after start could only be left out without a word or stop
   a trace halfway; checked at start, a bad file is said once, before anything is labelled.
5. **Memory-mapped, read-only.** The file is mapped once per process (`memmap2`, MIT or Apache-2.0, ADR-0007;
   on Unix with the advice that reads are random, so the system reads no pages around a search). The sets are
   searched in place as before (`src/compact.rs` unchanged): only the pages a search touches are read, and they
   are the system's cache of the file, which it can drop, not the program's memory. Making a map is the one
   `unsafe` call of ChainTrail's crates: `ct-labels` denies `unsafe_code` instead of the workspace's forbid,
   and allows it on that one function, whose comment says what it relies on. A map is undefined behaviour if the
   file under it is changed in place while the program runs. The file is the program's own, opened read-only;
   on Windows it is held open with sharing that lets no one write to it; an update replaces it by a new file, which
   leaves a running program on the old one. Writing into the installed file in place needs the right to write
   to the program's folder, which is also the right to replace the program.
6. **Every test means what it meant.** The digest test (`built_in_address_sets_are_sound_and_found`) and the
   equivalence test (`built_in_sets_answer_as_their_source_files`) of ADR-0087 read the sets from the data file
   as the program does. New tests: a file as built opens and its sets are found by its index; a byte changed in
   the head or any set, a file cut short or made longer, and an index that does not tile the file are refused,
   naming the part; the parts are shared among threads and any one that differs is found; the file is looked
   for in the program's folder and then where it was built; the whole file's SHA-256 is the one compiled in and
   its parts tile it.

## Consequences

Measured on the same machine before and after (release builds; test builds with `debug = 0`):

| | Before | After |
|---|---|---|
| `chaintrail` (release) | 270.8 MB | 31.5 MB + 239.4 MB data file |
| `chaintrail-app` (release) | 274.3 MB | 35.1 MB + the data file |
| `.deb` (Linux installer) | 254.0 MB, 268.9 MB installed | 254.0 MB, 269.0 MB installed |
| Target folder after `cargo test --workspace --no-run` | 6.9 GB | 3.7 GB |
| of which test programs and examples (`deps`, `examples`) | 3.9 GB | 1.4 GB |
| Largest test programs | `chaintrail` 301.7 MB, `ct_service` 298.4 MB, `error_rates` 264.0 MB, `ct_labels` 251.6 MB | `chaintrail` 62.4 MB, `ct_service` 59.1 MB, `ct_labels` 12.4 MB |
| `libct_labels` (rlib) | 498.0 MB | 19.6 MB |
| Label lookup, Bitcoin P2PKH / P2SH / Tron / Ethereum | 31 to 36 / 5.0 to 5.6 / 0.8 to 1.4 / 0.3 µs | 32 to 35 / 4.6 to 5.4 / 0.7 to 0.9 / 0.3 µs |
| Peak memory, `chaintrail labels lookup` (Bitcoin; Tron) | 99 to 100 MB; 94 MB | 101 to 102 MB; 96 MB |
| `chaintrail serve`: ready; idle | 275 ms; 102 MB | 259 to 286 ms; 104 MB |

- The download and the installed size are as before: the same bytes, in a file beside the program instead of
  inside it. What shrinks is every build: each program and test that links the labels is about 240 MB smaller,
  so a workspace test build takes about half the disk and links faster. The build's output folder holds the
  file once per build profile (239 MB), and the desktop shell's builds hold a copy beside the program.
- The incremental-compilation cache, on by default outside CI, is most of what is left (1.5 GB after, 3.1 GB
  before); CI builds without it.
- Peak memory of a lookup rose by about 2 MB: the check's threads and their read buffers. The desktop app at
  rest holds about 104 MB of its own memory and about 12 MB of the file's pages, which the system can drop.
- An installer build must keep the file in `tauri.conf.json`'s resources; the workflows fail without it
  beside the program, in the .deb or in the macOS app. The Windows installers are not opened by a check.
- The repository still grows by each refreshed set file (ADR-0062). Moving the set files' history out of the
  repository, and a small set for test builds, are not done here.
