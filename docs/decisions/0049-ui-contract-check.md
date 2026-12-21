# 0049: The UI contract is checked against the Rust types, not generated

**Status:** Accepted (2026-12-13).

## Context
`app/ui/src/api/types.ts` (about 1,500 lines) mirrors the Rust types the UI receives
(`ct-service::views` and the trace reports and graphs of `ct-trace`), and the command names exist
in three places: the HTTP server (`crates/ct-cli/src/serve.rs`), the desktop shell's handler list
(`app/src-tauri/src/main.rs`) and the UI's `Commands` table. The independent review of 2026-12-13
(engineer, suggestion 11) found nothing that keeps them in step: a renamed field or a new command
in one place would only show up as a broken page.

Generating the TypeScript from Rust (ts-rs, MIT; or a JSON schema export) was considered. It
would mean a derive on about 120 types across four crates (`ct-core` included, which has no
serialisation dependencies beyond serde today), and the hand-written file carries what a
generator cannot: the comments written for the UI, the narrowing of `serde_json::Value` and of
units strings, and the unions shaped for TypeScript narrowing. The drift that matters is in names.

## Decision
1. `crates/ct-service/tests/ui_contract.rs` reads the Rust sources and `types.ts` as text and
   fails when, for a serialised struct with an interface of the same name, the field names differ
   (an optional field must still be present), or when a variant of an internally tagged enum is
   missing from the union of the same name. Rust types `types.ts` names differently are listed in
   the test (`RENAMED`). Field types are not compared.
2. The same test fails when the command names differ between `serve.rs`, the desktop handler list
   and `Commands`; the few exceptions (commands only the desktop has, only the HTTP server has, or
   that `client.ts` calls directly) are listed in it.
3. No new dependency. It runs with `cargo test --workspace` in CI.

## Consequences
- A field or command added on one side only fails CI; the fix is to add it on the other side.
- Types are still compared by hand (`number` against `u64`, a units string against `u128`).
- The parser relies on rustfmt and Prettier layout; it asserts it compared at least 40 types, so a
  change of layout that blinds it fails too.
