//! What the label data says about a trace's points beyond what the trace's record carries
//! (review 5, investigator findings 6 and 8), read from the label data the trace used, as it
//! ends. Display only: the report, its leads and what any of them states are unchanged.
//!
//! - The start address's label: the engine never looks up a backward trace's start (it traces
//!   back from the payer), so a trace back from a Tornado Cash deposit called the pool
//!   "Start: 0xd90e2f…24f31b" although a High label names it.
//! - The dates a sanctions label's source lists its address from (and to): before or after
//!   that date is a compliance reader's first question, and the record carries only the
//!   pack's own date ("as of").
//! - Every label the trace shows, as the label data records it (ADR-0083): who stands behind
//!   it (an exchange's own list, an official record, our match) and its caution, which the
//!   trace's claim (pack, confidence, date) does not carry.

use ct_core::{Address, Claim, EntityCategory, LabelLookup};
use ct_labels::LabelIndex;
use ct_trace::LabelSeen;

use crate::views::{LabelNotesView, ListingView, TraceLabelView};

/// The notes for a trace: `starts` are the addresses it starts at, `shown` the labelled
/// points its record names (leads with a label and the labels it passed), each with the
/// label's claim. `None` when there is nothing to note.
pub(crate) fn notes<'a>(
    labels: &LabelIndex,
    starts: impl IntoIterator<Item = &'a Address>,
    shown: &[(&'a Address, Option<EntityCategory>, &'a Claim)],
    paid_by: impl IntoIterator<Item = &'a Address>,
) -> Option<LabelNotesView> {
    // Who sent a forward trace's payment, where a label names them: the engine never looks the
    // payer up (it follows the payment), and the UI must not call a perpetrator's funds "your"
    // money. Labels, with their claims: never findings.
    let mut senders: Vec<LabelSeen> = Vec::new();
    for a in paid_by {
        if senders.iter().any(|l| &l.address == a) {
            continue;
        }
        if let Some(l) = labels.lookup(a) {
            senders.push(LabelSeen {
                address: l.address,
                entity: l.entity,
                category: l.category,
                claim: l.claim,
            });
        }
    }
    let mut start: Vec<LabelSeen> = Vec::new();
    for a in starts {
        if shown.iter().any(|(s, _, _)| *s == a) || start.iter().any(|l| &l.address == a) {
            continue;
        }
        if let Some(l) = labels.lookup(a) {
            start.push(LabelSeen {
                address: l.address,
                entity: l.entity,
                category: l.category,
                claim: l.claim,
            });
        }
    }
    let mut listings: Vec<ListingView> = Vec::new();
    let all = shown.iter().map(|&(a, c, claim)| (a, c, claim)).chain(
        start
            .iter()
            .map(|l| (&l.address, Some(l.category), &l.claim)),
    );
    for (address, category, claim) in all {
        if category != Some(EntityCategory::Sanctioned) {
            continue;
        }
        let Claim::Attribution { source, .. } = claim else {
            continue;
        };
        for r in labels.all(address) {
            if &r.pack_id != source || (r.listed_from.is_none() && r.listed_to.is_none()) {
                continue;
            }
            let listing = ListingView {
                address: address.to_string(),
                entity: r.entity.clone(),
                pack: r.pack_id.clone(),
                listed_from: r.listed_from.clone(),
                listed_to: r.listed_to.clone(),
            };
            if !listings.iter().any(|l| {
                l.address == listing.address && l.pack == listing.pack && l.entity == listing.entity
            }) {
                listings.push(listing);
            }
        }
    }
    // Each label shown, by the record of the pack its claim names (of the same category where
    // the trace says one: one pack can name an address twice).
    let mut shown_labels: Vec<TraceLabelView> = Vec::new();
    let all = shown.iter().map(|&(a, c, claim)| (a, c, claim)).chain(
        start
            .iter()
            .map(|l| (&l.address, Some(l.category), &l.claim)),
    );
    for (address, category, claim) in all {
        let Claim::Attribution { source, .. } = claim else {
            continue;
        };
        let records = labels.all(address);
        let from_pack = || records.iter().filter(|r| &r.pack_id == source);
        let Some(r) = from_pack()
            .find(|r| category.is_none_or(|c| c == r.category))
            .or_else(|| from_pack().next())
        else {
            continue;
        };
        let address = address.to_string();
        if !shown_labels.iter().any(|l| {
            l.address == address && l.label.pack == r.pack_id && l.label.entity == r.entity
        }) {
            shown_labels.push(TraceLabelView {
                address,
                label: crate::label_view(r),
            });
        }
    }
    (!start.is_empty() || !listings.is_empty() || !shown_labels.is_empty() || !senders.is_empty())
        .then_some(LabelNotesView {
            start,
            listings,
            labels: shown_labels,
            senders,
        })
}

/// [`notes`] for a Bitcoin trace: it starts at its seed outputs' addresses.
/// `paid_by`: the addresses the seed transactions spent from (forward; none backward).
pub(crate) fn bitcoin<'a>(
    labels: &LabelIndex,
    r: &'a ct_trace::TraceReport,
    paid_by: impl IntoIterator<Item = &'a Address>,
) -> Option<LabelNotesView> {
    let mut shown: Vec<(&Address, Option<EntityCategory>, &Claim)> = r
        .leads
        .iter()
        .filter_map(|l| Some((l.address.as_ref()?, l.category, &l.claim)))
        .filter(|(_, _, c)| matches!(c, Claim::Attribution { .. }))
        .collect();
    shown.extend(
        r.labels_seen
            .iter()
            .map(|l| (&l.address, Some(l.category), &l.claim)),
    );
    notes(
        labels,
        r.seed_outputs.iter().filter_map(|o| o.address.as_ref()),
        &shown,
        paid_by,
    )
}

/// [`notes`] for an account trace: it starts at the seed payment's recipient (forward, the
/// address holding the traced funds; backward, where the payment ended), as the UI draws it.
pub(crate) fn account(
    labels: &LabelIndex,
    r: &ct_trace::account::AccountTraceReport,
) -> Option<LabelNotesView> {
    let mut shown: Vec<(&Address, Option<EntityCategory>, &Claim)> = r
        .leads
        .iter()
        .filter_map(|l| Some((l.address.as_ref()?, l.category, &l.claim)))
        .filter(|(_, _, c)| matches!(c, Claim::Attribution { .. }))
        .collect();
    shown.extend(
        r.labels_seen
            .iter()
            .map(|l| (&l.address, Some(l.category), &l.claim)),
    );
    let forward = r.direction == ct_trace::Direction::Forward;
    notes(
        labels,
        std::iter::once(&r.seed_to),
        &shown,
        forward.then_some(&r.seed_from),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Chain, Confidence};

    const POOL: &str = "0xd90e2f925da726b50c4ed8d0fb90ad053324f31b";
    const LAZARUS: &str = "0x098b716b8aaf21512996dc57eb0615e2383e2f96";

    fn index() -> LabelIndex {
        let mut index = LabelIndex::new();
        index
            .add_pack_text(
                r#"
[pack]
id = "test-mixers"
title = "Mixers"
source = "https://example.org/mixers"
licence = "CC0-1.0"
category = "mixer"
confidence = "high"
caution = "The pool's own contract: who deposited is not known."

[[group]]
entity = "Tornado Cash: 100 ETH"
ethereum = ["0xd90e2f925da726b50c4ed8d0fb90ad053324f31b"]
"#,
                "test-mixers.toml",
                "built-in",
            )
            .unwrap();
        index
            .add_pack_text(
                r#"
[pack]
id = "test-sdn"
title = "Sanctions"
source = "https://example.org/sdn"
licence = "Public domain"
category = "sanctioned"
confidence = "high"
basis = "official_act"

[[group]]
entity = "LAZARUS GROUP"
listed_from = "2022-04-14"
ethereum = ["0x098b716b8aaf21512996dc57eb0615e2383e2f96"]
"#,
                "test-sdn.toml",
                "built-in",
            )
            .unwrap();
        index
    }

    fn eth(a: &str) -> Address {
        Address::parse(Chain::Ethereum, a).unwrap()
    }

    #[test]
    fn a_start_with_a_label_is_named_and_a_sanctions_label_dated() {
        let index = index();
        let (pool, lazarus) = (eth(POOL), eth(LAZARUS));
        let claim = index.lookup(&lazarus).unwrap().claim;
        // A backward trace from the pool to the sanctioned source: the pool's label is the
        // start's, the source's listing date is noted.
        let found = notes(
            &index,
            [&pool],
            &[(&lazarus, Some(EntityCategory::Sanctioned), &claim)],
            [],
        )
        .unwrap();
        assert_eq!(found.start.len(), 1);
        assert_eq!(found.start[0].entity, "Tornado Cash: 100 ETH");
        assert_eq!(found.start[0].category, EntityCategory::Mixer);
        assert_eq!(found.start[0].claim.confidence(), Confidence::High);
        assert_eq!(found.listings.len(), 1);
        let l = &found.listings[0];
        assert_eq!(
            (l.address.as_str(), l.entity.as_str(), l.pack.as_str()),
            (lazarus.as_str(), "LAZARUS GROUP", "test-sdn")
        );
        assert_eq!(l.listed_from.as_deref(), Some("2022-04-14"));
        assert_eq!(l.listed_to, None);
        // Both labels shown travel with their whole record: who stands behind each and its
        // caution (ADR-0083), the end's and the start's.
        assert_eq!(found.labels.len(), 2);
        let sdn = &found.labels[0];
        assert_eq!(sdn.address, lazarus.as_str());
        assert_eq!(sdn.label.pack, "test-sdn");
        assert_eq!(sdn.label.basis, Some(ct_labels::Basis::OfficialAct));
        assert_eq!(sdn.label.listed_from.as_deref(), Some("2022-04-14"));
        assert_eq!(sdn.label.caution, None);
        let start = &found.labels[1];
        assert_eq!(start.address, pool.as_str());
        assert_eq!(
            start.label.caution.as_deref(),
            Some("The pool's own contract: who deposited is not known.")
        );
        // A start the record already names is not noted again; a start that is itself on a
        // sanctions list is dated too.
        let found = super::notes(
            &index,
            [&lazarus],
            &[(&lazarus, Some(EntityCategory::Sanctioned), &claim)],
            [],
        )
        .unwrap();
        assert!(found.start.is_empty());
        assert_eq!(found.listings.len(), 1);
        let notes = super::notes(&index, [&lazarus], &[], []).unwrap();
        assert_eq!(notes.start[0].entity, "LAZARUS GROUP");
        assert_eq!(notes.listings[0].listed_from.as_deref(), Some("2022-04-14"));
        // Nothing to say: no note at all.
        let unlabelled = eth("0x1111111111111111111111111111111111111111");
        assert!(super::notes(&index, [&unlabelled], &[], []).is_none());
        // Who sent the payment, where a label names them: noted apart from the start, and an
        // unlabelled sender is not noted.
        let sent = super::notes(
            &index,
            [&unlabelled],
            &[],
            [&lazarus, &unlabelled, &lazarus],
        )
        .unwrap();
        assert!(sent.start.is_empty());
        assert_eq!(sent.senders.len(), 1);
        assert_eq!(sent.senders[0].entity, "LAZARUS GROUP");
        // A label from another pack than the one the trace used carries no date of its own.
        let other = Claim::Attribution {
            source: "another-pack".into(),
            confidence: Confidence::High,
            as_of: None,
            url: None,
        };
        assert!(
            super::notes(
                &index,
                [&unlabelled],
                &[(&lazarus, Some(EntityCategory::Sanctioned), &other)],
                [],
            )
            .is_none()
        );
    }
}
