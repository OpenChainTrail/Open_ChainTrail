# Investigate tagged PDF support

- **Branch:** `copilot/tagged-pdf`
- **State:** ready for review
- **Updated:** 2026-12-21
- **Asked for by:** issue 93

## Done
Confirmed pdf-lib 1.17.1 has metadata, language, and low-level catalog access but no structure-tagging API.

## Next step
None. A real tagged PDF needs a tagging-capable dependency or a complete low-level structure tree implementation.

## Checks
No code changed; no lint or tests needed.

## Open questions
Whether the owner approves a new PDF dependency or ADR-0007 decision.

## Do not
Pretend PDF metadata or language settings are structure tags.
