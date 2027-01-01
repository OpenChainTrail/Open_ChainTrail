//! What the label data says about a trace's points beyond what the trace's record carries,
//! read from the label data the trace used, as it
//! ends. Display only: the report, its leads and what any of them states are unchanged.
//!
//! - The start address's label: the engine never looks up a backward trace's start (it traces
//!   back from the payer), so a trace back from a Tornado Cash deposit called the pool
//!   "Start: 0xd90e2f…24f31b" although a High label names it.
//! - The dates a sanctions label's source lists its address from (and to): before or after
//!   that date is a compliance reader's first question, and the record carries only the
//!   pack's own date ("as of").
//! - A sanctioned person's address that is a deposit address at a service: the trace goes by the
//!   service's label and stops there, so the person's entry is said here (ADR-0165).
//! - Every label the trace shows, as the label data records it (ADR-0083): who stands behind
//!   it (an exchange's own list, an official record, our match) and its caution, which the
//!   trace's claim (pack, confidence, date) does not carry.

use ct_core::{Address, Chain, Claim, EntityCategory, LabelLookup};
use ct_labels::LabelIndex;
use ct_trace::LabelSeen;

use crate::views::{LabelNotesView, ListingView, NameFromView, TraceLabelView};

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
        senders.extend(listed_person(labels, a));
        if let Some(l) = labels.lookup(a) {
            senders.push(LabelSeen {
                entity: l.shown().to_string(),
                address: l.address,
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
        start.extend(listed_person(labels, a));
        if let Some(l) = labels.lookup(a) {
            start.push(LabelSeen {
                entity: l.shown().to_string(),
                address: l.address,
                category: l.category,
                claim: l.claim,
            });
        }
    }
    // The person's entry of an end that goes by the service's label: said with the trace's own.
    let persons: Vec<LabelSeen> = shown
        .iter()
        .filter(|(_, c, _)| *c != Some(EntityCategory::Sanctioned))
        .filter_map(|(a, _, _)| listed_person(labels, a))
        .collect();
    let every = || {
        shown.iter().map(|&(a, c, claim)| (a, c, claim)).chain(
            start
                .iter()
                .chain(&persons)
                .map(|l| (&l.address, Some(l.category), &l.claim)),
        )
    };
    let mut listings: Vec<ListingView> = Vec::new();
    for (address, category, claim) in every() {
        if category != Some(EntityCategory::Sanctioned) {
            continue;
        }
        let Claim::Attribution { source, .. } = claim else {
            continue;
        };
        // Without a date there is nothing to set the transfers against, but an end that goes by
        // another label must still say the entry.
        let hidden = persons.iter().any(|l| &l.address == address);
        for r in labels.all(address) {
            if &r.pack_id != source
                || r.category != EntityCategory::Sanctioned
                || (!hidden && r.listed_from.is_none() && r.listed_to.is_none())
            {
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
    for (address, category, claim) in every() {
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
            l.address == address && l.label.pack == r.pack_id && l.label.entity == r.shown()
        }) {
            shown_labels.push(TraceLabelView {
                address,
                label: crate::label_commands::label_view(r),
            });
        }
    }
    (!start.is_empty() || !listings.is_empty() || !shown_labels.is_empty() || !senders.is_empty())
        .then_some(LabelNotesView {
            start,
            listings,
            labels: shown_labels,
            senders,
            names: Vec::new(),
        })
}

/// The sanctions list's entry of a person whose address goes by a service's label (ADR-0165).
fn listed_person(labels: &LabelIndex, a: &Address) -> Option<LabelSeen> {
    let l = labels.listed_customer(a)?.0.to_label();
    Some(LabelSeen {
        entity: l.shown().to_string(),
        address: l.address,
        category: l.category,
        claim: l.claim,
    })
}

/// The labels inferred names rest on. The engine writes them into the claim's evidence ("labelled
/// Shakepay by list-101 …") beside the address that carries each; the record is taken from the
/// label data only where that address has a label of that name from that pack, never from the text alone.
fn names_from<'a>(
    labels: &LabelIndex,
    ends: impl IntoIterator<Item = (Option<&'a Address>, &'a Claim)>,
) -> Vec<NameFromView> {
    let mut out: Vec<NameFromView> = Vec::new();
    for (of, claim) in ends {
        let (Some(of), Claim::Inference { evidence, .. }) = (of, claim) else {
            continue;
        };
        if !evidence.iter().any(|e| e.contains("labelled ")) {
            continue;
        }
        let words = evidence
            .iter()
            .flat_map(|e| e.split(|c: char| !c.is_ascii_alphanumeric()))
            .filter(|w| w.len() >= 26);
        for word in words {
            // One key runs addresses on several chains: the labelled one can be on another.
            let chains = std::iter::once(of.chain()).chain(Chain::ALL);
            let found = chains
                .filter_map(|c| Address::parse(c, word).ok())
                .find_map(|a| {
                    let r = labels.all(&a).into_iter().find(|r| {
                        let said = format!("labelled {} by {}", r.shown(), r.pack_id);
                        evidence.iter().any(|e| e.contains(&said))
                    })?;
                    Some((a, crate::label_commands::label_view(&r)))
                });
            let Some((address, label)) = found else {
                continue;
            };
            if !out.iter().any(|n| {
                n.of == of.as_str() && n.label.pack == label.pack && n.label.entity == label.entity
            }) {
                out.push(NameFromView {
                    of: of.to_string(),
                    address: address.to_string(),
                    label,
                });
            }
        }
    }
    out
}

fn with_names(notes: Option<LabelNotesView>, names: Vec<NameFromView>) -> Option<LabelNotesView> {
    if names.is_empty() {
        return notes;
    }
    Some(LabelNotesView {
        names,
        ..notes.unwrap_or_default()
    })
}

/// [`notes`] for a Bitcoin trace: it starts at its seed outputs' addresses.
/// `paid_by`: the addresses the seed transactions spent from. Traced back from a whole transaction
/// they are the engine's start, whose labels it does not report: said here as the senders, or the
/// first labelled address on the way back would stand there as a plain one.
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
    let back = r.direction == ct_trace::Direction::Backward;
    let (sent, passed): (Vec<_>, Vec<_>) = paid_by.into_iter().partition(|_| !back);
    let mut unsaid: Vec<LabelSeen> = Vec::new();
    for a in passed {
        if shown.iter().any(|(s, _, _)| *s == a) || unsaid.iter().any(|l| &l.address == a) {
            continue;
        }
        unsaid.extend(labels.lookup(a).map(|l| LabelSeen {
            entity: l.shown().to_string(),
            address: l.address,
            category: l.category,
            claim: l.claim,
        }));
    }
    shown.extend(
        unsaid
            .iter()
            .map(|l| (&l.address, Some(l.category), &l.claim)),
    );
    let found = notes(
        labels,
        r.seed_outputs.iter().filter_map(|o| o.address.as_ref()),
        &shown,
        sent,
    );
    let found = match unsaid.is_empty() {
        true => found,
        false => Some(LabelNotesView {
            senders: unsaid,
            ..found.unwrap_or_default()
        }),
    };
    let ends = r.leads.iter().map(|l| (l.address.as_ref(), &l.claim));
    with_names(found, names_from(labels, ends))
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
    let found = notes(
        labels,
        // A trace from several starts lists every one, the first included.
        std::iter::once(&r.seed_to).chain(r.starts.iter().map(|s| &s.to)),
        &shown,
        std::iter::once(&r.seed_from)
            .chain(r.starts.iter().map(|s| &s.from))
            .filter(|_| forward),
    );
    let ends = r.leads.iter().map(|l| (l.address.as_ref(), &l.claim));
    with_names(found, names_from(labels, ends))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::Confidence;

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

    /// "Shakepay" is a third party's name for a neighbouring address: who gave it, and its caution, go
    /// with the end it names; a name only the text claims has no record.
    #[test]
    fn the_label_an_inferred_name_rests_on_goes_with_the_end() {
        let index = index();
        let end = eth("0x1111111111111111111111111111111111111111");
        let claim = |entity: &str| Claim::Inference {
            heuristic: "account.deposit_address".into(),
            confidence: Confidence::Medium,
            evidence: vec![
                format!(
                    "every payment from this address (3) forwarded its whole balance to {POOL}"
                ),
                format!(
                    "labelled {entity} by test-mixers (as of 2026-01-01): https://example.org/mixers"
                ),
            ],
        };
        let named = claim("Tornado Cash: 100 ETH");
        let found = names_from(&index, [(Some(&end), &named), (Some(&end), &named)]);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].of.as_str(), found[0].address.as_str()),
            (end.as_str(), POOL)
        );
        assert!(
            found[0]
                .label
                .caution
                .as_deref()
                .unwrap()
                .starts_with("The pool's own")
        );
        assert!(names_from(&index, [(Some(&end), &claim("Somebody Else"))]).is_empty());
        assert!(names_from(&index, [(None, &named)]).is_empty());
        assert_eq!(with_names(None, found).unwrap().names.len(), 1);
        assert!(with_names(None, Vec::new()).is_none());
    }

    /// ADR-0165: an end that goes by the service still says whose entry the address is, as does a
    /// sender and a start.
    #[test]
    fn a_listed_persons_deposit_address_is_said_beside_the_service() {
        let mut index = index();
        for (id, more) in [
            (
                "test-person",
                "category = \"sanctioned\"\nconfidence = \"high\"\n[[group]]\nentity = \"A PERSON\"\nnote = \"SDN uid 1; Individual\"\n",
            ),
            (
                "test-wallets",
                "category = \"exchange\"\nconfidence = \"medium\"\n[[group]]\nentity = \"An Exchange\"\nrole = \"deposit address of one customer at the exchange\"\n",
            ),
        ] {
            let text = format!(
                "[pack]\nid = \"{id}\"\ntitle = \"T\"\nsource = \"https://example.org\"\nlicence = \"CC0-1.0\"\n{more}ethereum = [\"0x2222222222222222222222222222222222222222\"]\n"
            );
            index.add_pack_text(&text, id, "built-in").unwrap();
        }
        let a = eth("0x2222222222222222222222222222222222222222");
        let end = index.lookup(&a).unwrap();
        assert_eq!(end.entity, "An Exchange");
        let found = notes(&index, [], &[(&a, Some(end.category), &end.claim)], []).unwrap();
        assert_eq!(found.listings.len(), 1);
        assert_eq!(found.listings[0].entity, "A PERSON");
        let names = |l: &[LabelSeen]| l.iter().map(|l| l.entity.clone()).collect::<Vec<_>>();
        let shown: Vec<&str> = found
            .labels
            .iter()
            .map(|l| l.label.entity.as_str())
            .collect();
        assert_eq!(shown, ["An Exchange", "A PERSON"]);
        let found = notes(&index, [&a], &[], [&a]).unwrap();
        assert_eq!(names(&found.start), ["A PERSON", "An Exchange"]);
        assert_eq!(names(&found.senders), ["A PERSON", "An Exchange"]);
    }

    /// Traced back from a whole transaction, the addresses that paid it are the engine's start and
    /// not among the labels it reports: the ransom's own address stood without its name.
    #[test]
    fn a_trace_back_from_a_whole_transaction_names_who_paid_it() {
        use ct_trace::testing::{MemoryBitcoin, addr, tx, txid, with_funding};
        let (ransom, service) = (addr(1), addr(2));
        let paid = tx(
            &txid(9),
            800_000,
            &[(&txid(1), 0, &ransom, 60_000)],
            &[(&service, 59_000)],
        );
        let mut labels = LabelIndex::new();
        labels
            .add_pack_text(
                &format!(
                    "[pack]\nid = \"t\"\ntitle = \"T\"\nsource = \"https://example.org\"\nlicence = \"CC0-1.0\"\ncategory = \"ransomware\"\nconfidence = \"high\"\n[[group]]\nentity = \"A RANSOM\"\nbitcoin = [\"{}\"]\n",
                    ransom.as_str()
                ),
                "t",
                "built-in",
            )
            .unwrap();
        let provider = MemoryBitcoin::new(with_funding([paid.clone()]));
        let config = ct_trace::TraceConfig {
            direction: ct_trace::Direction::Backward,
            ..Default::default()
        };
        let mut r = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(ct_trace::trace_bitcoin(
                &provider,
                &labels,
                ct_trace::Seed::Tx {
                    txid: paid.txid.clone(),
                },
                config,
                &mut |_| {},
            ))
            .unwrap();
        r.labels_seen.clear();
        r.leads.clear();
        let found = bitcoin(&labels, &r, [&ransom, &ransom]).unwrap();
        assert_eq!(found.senders.len(), 1);
        assert_eq!(found.senders[0].entity, "A RANSOM");
        assert!(found.labels.iter().any(|l| l.label.entity == "A RANSOM"));
        // One the report names itself is not said twice.
        r.labels_seen = found.senders;
        assert!(bitcoin(&labels, &r, [&ransom]).unwrap().senders.is_empty());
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

    /// Every start's sender and recipient is looked up, not only the first one's.
    #[test]
    fn a_trace_from_several_starts_names_the_sender_of_each() {
        let index = index();
        let mut r = serde_json::from_str::<crate::views::AccountTraceView>(include_str!(
            "../../../app/ui/fixtures/synthetic-eth_trace_forward.json"
        ))
        .unwrap()
        .report;
        assert!(account(&index, &r).is_none_or(|n| n.senders.is_empty() && n.start.is_empty()));
        let start = |from: &Address, to: &Address| ct_trace::account::AccountStartTransfer {
            tx: r.seed_tx.clone(),
            from: from.clone(),
            to: to.clone(),
            time: r.seed_time,
            amount: 1,
            traced: 1,
        };
        let eth = |a: &str| Address::parse(ct_core::Chain::Ethereum, a).unwrap();
        let starts = vec![
            start(&r.seed_from, &r.seed_to),
            start(&eth(LAZARUS), &eth(POOL)),
        ];
        r.starts = starts;
        let found = account(&index, &r).unwrap();
        assert_eq!(found.senders[0].entity, "LAZARUS GROUP");
        assert_eq!(found.start[0].entity, "Tornado Cash: 100 ETH");
    }
}
