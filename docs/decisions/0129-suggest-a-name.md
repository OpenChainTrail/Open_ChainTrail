# 0129: At an end no label names, "Suggest a name" opens a public form

**Status:** Accepted (2026-12-24). The owner approved the link and the form for version 0.1.0.

## Context
Many traces end at a wallet that behaves like a service's and that no label names. The app says how the person can
find the name for themselves (ADR-0086): an explorer's page, and a label from their own withdrawal. Somebody who
already knows the name, because they withdrew from that exchange, the company publishes the address or a court
document prints it, was not asked. The list of the names missing most (ADR-0106) asked for a source and pointed to
the page about wrong labels.

An open call for names has three dangers: a private person's name in public, somebody's own trace made public
without their noticing, and a rumour that becomes a label.

## Decision
1. **A form on GitHub**, `.github/ISSUE_TEMPLATE/suggest-a-name.yml`: the address, its chain, who it belongs to, and
   how the person knows. It says first that the page is public, that private people are never named in the app, and
   that somebody's word alone does not become a label.
2. **One quiet line in the app**, after the other offers: "Know which company or service this is? Suggest a name (a
   public form on GitHub: anybody can read this address there)". It stands under the Story's answer where the
   answer's own end has no name, and under "What you can do now" at any other such end. It is a link, never a
   button: what to report, the freeze route and the records request stay the main actions.
3. **The link hands over the address and its chain, and nothing else:** no trace, no amount, no transaction
   (`suggestNameHref`, beside the wrong-label link and with the same address of the project).
4. **Only where a company or a service is likely at that very address** (`suggestName` in `lib/nextSteps.ts`): the
   trace itself found it by how the address behaves, as a busy wallet, a deposit address, a sweep or a batch
   payout, with Medium or High confidence. Forward and backward.
5. **Never anywhere else, since the wallet may be a private person's:** not where money rests, at a limit, at a
   quiet wallet, or past a service, whose payments go to its customers (ADR-0077). A wallet that is "busy" only
   because the person set the history limit low is not asked about. An address paid that is too busy to read is
   asked about only in the rule's high band: below that it may as well be the wallet of whoever was paid (ADR-0066).
6. **Nor where a name is known:** a label of any confidence, a service inferred from the sweep, a bridge, a swap
   network's own record (ADR-0104). "Possibly an address at" an exchange (ADR-0100) is not the end's name, so the
   line stays there. Nor in a documented case, which everybody opens from the start page.
7. **The demo opens no public form.** Its addresses are recorded or made up, so it says "Suggest a name (not in the
   demo)". `?mock=1&suggest=1` shows the link as the app does, for the browser checks.
8. **A suggestion is a hint.** It becomes a label only with proof the project can check itself, with the confidence
   that proof earns and its source named. What counts, what happens and what is never taken is in
   [LABEL_CORRECTIONS.md](../LABEL_CORRECTIONS.md#suggesting-a-name).

## Not done
- **A list to choose the chain from.** GitHub fills only text fields from a link. A list would stay empty, and the
  form would ask for what the app already knows. The chain is a text field whose description names the six chains.
- **The line on the address page.** What that page is given holds no verdict on whether the address behaves like a
  service, and the screen works out none of its own (AGENTS.md). Shown at every address without a name, the line
  would ask about private people.

## Consequences
- The repository needs the label `suggest-a-name`: GitHub leaves out a label that does not exist.
- Somebody has to read the posts and answer them. A wrong one costs their time, never a wrong label.
- The trace can be wrong about a wallet: a person with many addresses can look like a service. That is why the form
  itself says that private people are not named, and why a person reads each post.
- The form has to be on the main branch before an app with the link goes out.
- Opening the link tells GitHub the address, as the wrong-label link does. Settings, PRIVACY.md and the README say
  so on the line they already had.
