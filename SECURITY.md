# Security policy

ChainTrail is used by people who have lost money and by those who help them, on their own
computers, with their own free API keys. A security problem in it can expose what they look up,
their keys or their case files. Please tell us about one privately, so it can be fixed before it
is known.

## How to report a vulnerability

Report it privately through GitHub:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**
   (direct link: <https://github.com/OpenChainTrail/Open_ChainTrail/security/advisories/new>).
3. Describe the problem; the form is seen only by you and the maintainers.

Please do **not** open a public issue, discussion or pull request for a vulnerability. If the
"Report a vulnerability" button is missing, open an issue that says only that you have a
security report and need a private way to send it, with no details; a maintainer will answer
there.

A useful report says:
- what an attacker can do, and what they need first (a web page the user visits, a case file the
  user opens, a program on the same computer, a data source that answers falsely…);
- the ChainTrail version (Settings, "Version") or the commit, and the operating system;
- the steps to see it, the smallest you can find. Use made-up or public data: never send your
  own API keys, case files with real victims' details or other personal data.

## What is in scope

- The desktop app and `chaintrail serve` (the local server for the browser): its access token,
  its Host check, reading requests, path handling.
- Files the app reads that someone else may have written: case files and their import, saved
  traces, evidence files, label packs.
- What the app writes for others: PDF, HTML and Excel reports, CSV files, the evidence bundle
  (for example script or formula injection, a checksum that does not check what it says).
- API keys: anywhere a key could leave the system's keychain or `settings.json` (logs, exports, error messages,
  requests to a host other than its own).
- Privacy: a request to a host that "Who sees your lookups" (Settings) and
  [PRIVACY.md](PRIVACY.md) do not list, or data sent that they do not say.
- The build and release pipeline: the GitHub workflows, dependencies, checksums and build
  attestations of the published installers.

Also welcome, through the ordinary issue tracker rather than this form: a wrong fact a trace
states, a wrong label (the "Wrong label" issue form), or a rule that presents a guess as a
fact. These are serious bugs for this project, but they are not secrets.

## What is not in scope

- The data sources themselves (mempool.space, blockstream.info, btcscan.org, mempool.emzy.de, Alchemy, Infura, TronGrid,
  ZAN and the others in PRIVACY.md): report their problems to them.
- Someone who already runs programs as the same user on the computer reading that user's own
  files (PRIVACY.md says where the keys and cases are kept and recommends disk encryption).
- Installers that are not code-signed yet: this is known and said in the README and every
  release's notes; check a download with its `SHA256SUMS` and attestation.
- Slowing the local server down from the same computer, and the free sources' rate limits.
- Reports produced by automated scanners without a way to exploit them.

## What to expect

ChainTrail is a free project kept by a small team in its spare time, so there is no paid
response team. What we aim for:
- an acknowledgement of your report within 7 days;
- within 30 days, an answer on whether it is a vulnerability and how and when it will be fixed;
- a fix in a new release, with a GitHub security advisory that credits you by the name you give
  (or not at all, if you prefer), once users have had the chance to update.

Only the newest release and the `main` branch receive security fixes.

Please give us a reasonable time to fix a problem before you publish it. Research done in good
faith on your own copy of ChainTrail and your own data is welcome; do not test against other
people's computers, and do not load the free data services ChainTrail uses (they are shared by
everyone).
