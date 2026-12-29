# 0171: API keys in the operating system's keychain

**Status:** Proposed (2026-12-28; the owner's yes is asked for before it is merged)

## Context
The keys a person saves in Settings were plain text in `settings.json`: readable by their account only on Linux and
macOS, and wherever that folder is copied or backed up. [ADR-0070](0070-local-server-and-saved-files-hardened.md) left
this open because the desktop shell could not be built then. An outside review of 2026-12-28 named it again.

## Decision
1. **Where.** Windows Credential Manager (on this computer only, never copied through a company's domain), the macOS
   login Keychain, the Secret Service on Linux (GNOME Keyring, KWallet). `ct-service/src/keychain.rs`, over the
   `keyring-core` crate and its store for each system (MIT or Apache-2.0, no C library on Linux). The desktop app and the
   command line use the same entry.
2. **One entry for all keys**, named after the data folder. A system that asks before it opens an entry then asks once,
   not five times, and two data folders never share keys.
3. **The file is the way in.** `settings.json` holds a key only where the keychain could not take it. A key found there
   is the newer one: it moves into the keychain at the start, or when the person presses "Try again". It leaves the file only after
   the keychain has given back exactly what was written, so a fault on the way costs no key. Keys saved by an earlier version move in
   the same way, with nothing to do.
4. **No keychain** (a Linux without a desktop, a server): the file is used as before, and Settings says beside each key
   that it is plain text and why. Refusing to save was rejected: those computers could then not trace Ethereum at all.
5. **A keychain that does not open** (locked, refused, no answer in 10 seconds at the start) never stops the app and never
   counts as "no key saved": Settings, and every place that asks for a key, say that the saved keys could not be read, with
   "Try again". A key typed meanwhile is kept in the file. Removing a key it may hold is refused, since the key would come back.
6. **Read once.** The keys are held in memory after the first read. The file keeps the time of the last writing, so a change
   made in another window or on the command line is read again.
7. **The command line** still takes a key from its environment variable first, and asks the keychain only without one.

## Consequences
- What this protects: copies of the data folder, backups, synced folders, other accounts, a file sent by mistake. It
  does not protect from a program running under the person's own account, which Windows and most Linux keyrings let read
  entries; PRIVACY.md says so.
- On macOS an app without a paid signature is a new program to the Keychain after every update: it asks once whether
  OpenChainTrail may use the entry. The command line is a program of its own and asks for itself.
- An earlier version opened after this one finds no keys and asks for them. A data folder moved to another computer or
  another path comes without them, and a file system may hold the old file's text until it is written over.
- The proxy stays in the settings file, a password in it included: whether to connect at all depends on it at every
  start, before anything may wait for a question.
- Tested on the real thing on each build machine (`crates/ct-service/tests/system_keychain.rs`, in `ci.yml` and
  `macos.yml`), and with a made-up keychain that is absent, locked, slow, full or failing (`settings.rs`, `keychain.rs`).
