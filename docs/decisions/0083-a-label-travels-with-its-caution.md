# 0083: A label travels with its caution

Status: Accepted (2026-12-20)

## Context

The label data says more about a label than a trace's record carries. A pack or a group can say who
stands behind the label (its basis, ADR-0044: an exchange's own list, an official record, our match) and
what the label does not establish (its caution: "joined the wallet by the site's rule alone; such a rule
can join another owner's addresses"). The Labels page and the address page show both.

A trace's record carries only the label's claim: its pack, confidence, date and source address. An outside
test found that the caution and the basis were gone everywhere a trace is read: the lead's details, the
Story, the PDF and short PDF, the CSV and the Excel workbook. A Medium label of a wallet-clustering site
read like any other label. A Low label read like a name: the Story's step lines said "63.75 BTC moved from
DarkSide (bc1q7eqw…)", DarkSide being a Low, crowdsourced label. The Excel "Labels" sheet was empty on a
trace with nine labelled ends: on Bitcoin, the record lists only the labels the trace went past.

## Decision

Display only: no rule, lead, amount or confidence changes, and the trace's record is unchanged.

1. **The label data's own record travels beside the trace.** When a trace ends, the service adds to its
   label notes (`label_notes.rs`, the place for what the label data says beside a trace) each label the
   trace shows (its ends', the ones it went past and its start's), as the label data records it: the
   record of the pack the label's claim names, of the same category where the trace gives one. A trace
   saved before this has none, and reads as before.
2. **The lead's details say who stands behind a label and its caution.** Beside the "Label" badge: the
   basis's short tag where it says more ("Own list", "Official record", "Our match") and "Caution", which
   opens in place to the caution. "What this means" adds the source's statement in the words of the label's
   own page. A labelled point that is not a lead shows the same.
3. **A Low label is said as a label in lines.** The Story's step sentences say "an address labelled
   “DarkSide” (Low, bc1q7eqw…)" and its step lines "DarkSide (Low)", never the name alone. Labels of
   Medium and High confidence read as before.
4. **Every report and export carries them.** A lead's "How it is known" adds the source's statement, and a
   "Caution" row follows it. The table of labels, now "Labelled addresses the trace met", lists the ends'
   labels too, with the basis's tag and the caution in its "Basis" cell. The leads' CSV and the Excel leads
   sheet gain `label_stated_by` and `label_caution`. The Excel "Labels" sheet lists the ends too and gains
   `stated_by` and `caution`.

## Consequences

- What the Labels page says about a label is said wherever a trace that used it is read.
- Reports are a little longer where labels carry cautions.
- A caution changed in a later version of the label data shows in traces made after it; a saved trace
  keeps the caution it was made with.
