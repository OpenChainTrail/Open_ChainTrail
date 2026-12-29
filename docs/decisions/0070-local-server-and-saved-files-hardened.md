# 0070: The local server and saved files hardened (review 5's security batch)

**Status:** Accepted (2026-12-19: the owner left the fixes for independent review 5 to the overnight
work; suggestion 8 of that review is these points, with security findings m3 to m6 and p1 to p3).

## Context
Independent review 5's security reviewer found no critical or major problem. What held the score
back, besides unsigned installers and keys in a plain file (owner's steps, below), was a short list:

- No published way to report a vulnerability (m3).
- A saved trace whose graph pointed at a point it did not hold was accepted at saving and drew a
  programmer's error ("Cannot read properties of undefined") when opened (m4). The case store
  checked field types, not that the parts of a result agree.
- `chaintrail serve --token` puts the token in the process list (m5).
- A user's own label could not be removed in the app, and accepted line breaks and a `javascript:`
  source (m6, inert in the UI but not what a label should hold).
- Half-sent requests were held open with no limit (p1); a wrong token answered 401 before a foreign
  `Host` answered 403, so a rebinding page could tell a right token from a wrong one (p2); the page's
  files were served to any `Host` (p3).

## Decision
1. **SECURITY.md**: report privately through the repository's Security tab ("Report a
   vulnerability"), never a public issue; what is in scope; what to expect. No personal address. The
   owner switches on private vulnerability reporting in the repository's settings.
2. **A saved result must hang together** (`ct-service/src/cases/integrity.rs`): every link of its
   graph joins two points the graph holds, no two points share a name, and a point's lead is one of
   the trace's leads. Checked at saving (refused: "This trace was not saved: …"), at importing (the
   whole case refused, naming the trace: an import never half-happens) and at opening (a damaged file
   says so and what to do: run it again, or remove it; the rest of the case opens). A damaged record
   of facts says so in "Verify facts". A result the page still cannot draw is caught by the page's
   error boundary with the same plain sentence and "Run again with current data"; the program's own
   message is folded away for a bug report.
3. **The server's token** comes, in this order, from `--token` (its help says the process list shows
   it), `--token-file` (first line) or `CT_SERVE_TOKEN`, else a random one. 8 to 256 letters,
   digits, `-` or `_`; the error names where the bad token came from.
4. **The Host is checked first**, for every request including the page's files, then the token, then
   the size. A connection must send a request's headers within 15 seconds (hyper's header-read limit;
   `serve_connections` runs the accept loop itself, since `axum::serve` sets no such limit). Idle
   keep-alive connections close at the same limit; a request being answered (a long trace) is not
   affected.
5. **"Remove my label"** removes a label from the user's own pack only, by address and name
   (`label_remove`, `chaintrail labels remove`); a built-in label is never changed, and the answer
   says to report it instead. A label's name and source are one line; a source is a web address
   (`http`, `https`) or a plain reference, never another kind of link.

## Consequences
- A case file damaged in transit, or changed by hand so that its parts disagree, is refused as a
  whole with the trace named; the sender exports it again.
- Hand-made saved traces in tests must hang together (the UI's fixtures already do).
- Not done here, the owner's steps: signing the installers (ADR-0034 point 7); the keys in the
  operating system's keychain for the desktop app (the shell cannot be built in the session that
  made this; the owner-only file stays, and on Windows relies on the profile folder's permissions). The keychain
  came with [ADR-0172](0172-api-keys-in-the-system-keychain.md).
