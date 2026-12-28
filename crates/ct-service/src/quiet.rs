//! Names without where they come from (ADR-0168): what leaves the program to be read by people
//! says what an address is thought to be and how sure that is; the list a name is in, its date
//! and its page stay in the project's own records. The app's pages and reports do the same in
//! `app/ui/src/lib/quiet.ts`; the two give one list the same reference.

use std::borrow::Cow;

use ct_core::{Claim, CodeFamily, KeyFamily, Label};
use ct_labels::USER_PACK_ID;

use crate::evidence::Evidence;

/// A list's id as a reference that says nothing about it: the same for the same list, so two
/// labels of one list can still be told from two of different ones.
pub fn reference(pack: &str) -> String {
    match pack {
        "" | USER_PACK_ID => pack.to_string(),
        "ofac-sdn" => "sanctions-us".into(),
        "eu-sanctions" => "sanctions-eu".into(),
        "uk-sanctions" => "sanctions-uk".into(),
        _ => {
            // FNV-1a, 32 bits.
            let hash = pack.bytes().fold(0x811c_9dc5_u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
            });
            let kind = if pack.starts_with("court-") {
                "court"
            } else {
                "label"
            };
            format!("{kind}-{hash:08x}")
        }
    }
}

/// One line of what a name rests on, without the list it is in, its date and its page. The
/// engine writes such a part at the end of a line, or in brackets.
pub fn line(text: &str) -> Cow<'_, str> {
    let mut out = Cow::Borrowed(text);
    // "labelled X by pack (as of D): url" (`label_evidence` in ct-trace), at the end of its part.
    if let Some(at) = out.find("labelled ")
        && let Some(by) = out[at..].find(" by ").map(|i| at + i)
        && names_a_list(&out[by + 4..])
    {
        let end = out[by..].find(';').map_or(out.len(), |i| by + i);
        out = Cow::Owned(format!("{}{}", &out[..by], &out[end..]));
    }
    // "(list pack, counted D)".
    if let Some(at) = out.find(" (list ")
        && let Some(end) = out[at..].find(')').map(|i| at + i + 1)
    {
        out = Cow::Owned(format!("{}{}", &out[..at], &out[end..]));
    }
    out
}

/// Whether the words after "by" are a list's id and nothing but its date and page after it.
fn names_a_list(after: &str) -> bool {
    let id = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let rest = after.trim_start_matches(id);
    rest.len() < after.len()
        && (rest.is_empty()
            || rest.starts_with(';')
            || rest.starts_with(": ")
            || rest.starts_with(" (as of "))
}

/// What a claim says of its basis in a few words.
pub fn basis(claim: &Claim) -> String {
    match claim {
        Claim::Fact => "on-chain fact".into(),
        Claim::Inference { heuristic, .. } => format!("inferred ({heuristic})"),
        Claim::Attribution { source, .. } if source == USER_PACK_ID => "your label".into(),
        Claim::Attribution { .. } => "label".into(),
    }
}

fn label(l: &mut Label) {
    match &mut l.claim {
        Claim::Attribution { source, .. } if source == USER_PACK_ID => return,
        Claim::Attribution {
            source, url, as_of, ..
        } => {
            *source = reference(source);
            *url = None;
            *as_of = None;
        }
        Claim::Inference { evidence, .. } => {
            for e in evidence {
                *e = line(e).into_owned();
            }
        }
        Claim::Fact => {}
    }
    l.note = None;
}

fn keys(k: &mut KeyFamily) {
    k.source = reference(&k.source);
}

fn code(c: &mut CodeFamily) {
    c.source = reference(&c.source);
}

/// The facts a trace read, as they are handed out: every fact as it was read, the names in
/// them without where they come from.
pub(crate) fn evidence(e: &Evidence) -> Evidence {
    let mut e = e.clone();
    match &mut e {
        Evidence::Bitcoin { recording: r } => {
            r.labels
                .iter_mut()
                .flat_map(|m| m.values_mut().flatten())
                .chain(r.twins.values_mut())
                .for_each(label);
            r.keys.values_mut().for_each(keys);
        }
        Evidence::Account { recording: r } => {
            r.labels
                .iter_mut()
                .flat_map(|m| m.values_mut().flatten())
                .chain(r.twins.values_mut())
                .for_each(label);
            r.codes
                .iter_mut()
                .flat_map(|m| m.values_mut().flatten())
                .for_each(code);
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Address, Confidence, EntityCategory};

    #[test]
    fn a_line_of_evidence_loses_its_list_and_nothing_else() {
        for (said, left) in [
            (
                "labelled Binance by ex-binance (as of 2026-12-12): https://example.org/x",
                "labelled Binance",
            ),
            (
                "bc1q labelled Binance by ex-binance; 3 more inputs",
                "bc1q labelled Binance; 3 more inputs",
            ),
            (
                "as that of 52,400 contracts on Ethereum (list codes, counted 2026-12-22): a service",
                "as that of 52,400 contracts on Ethereum: a service",
            ),
        ] {
            assert_eq!(line(said), left);
        }
        for same in [
            "the address was busy: 12,000 transactions",
            "paid by one wallet",
            "3 labelled addresses paid by one wallet in one hour",
        ] {
            assert_eq!(line(same), same);
        }
    }

    /// The same references as `app/ui/src/lib/quiet.ts` gives (its test holds the same values).
    #[test]
    fn a_reference_is_the_apps_own() {
        assert_eq!(reference("a"), "label-e40c292c");
        assert_eq!(reference("court-exchange-wallets"), "court-1209a3e9");
        assert_eq!(reference("ofac-sdn"), "sanctions-us");
        assert_eq!(reference("user"), "user");
    }

    #[test]
    fn the_facts_handed_out_name_no_source_and_keep_the_rest() {
        let address = Address::detect("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").unwrap();
        let named = |source: &str| Label {
            address: address.clone(),
            entity: "Example".into(),
            category: EntityCategory::Exchange,
            claim: Claim::Attribution {
                source: source.into(),
                confidence: Confidence::Medium,
                as_of: Some("2026-12-12".into()),
                url: Some("https://example.org/x".into()),
            },
            note: Some("tagged there".into()),
        };
        let mut recording = ct_trace::testing::Recording {
            tip_height: Some(7),
            ..Default::default()
        };
        recording.labels = Some(
            [
                ("a".to_string(), Some(named("some-list"))),
                ("b".to_string(), Some(named(USER_PACK_ID))),
                ("c".to_string(), None),
            ]
            .into(),
        );
        let Evidence::Bitcoin { recording: out } = evidence(&Evidence::Bitcoin { recording })
        else {
            panic!("another kind")
        };
        assert_eq!(out.tip_height, Some(7));
        let labels = out.labels.unwrap();
        let a = labels["a"].as_ref().unwrap();
        assert_eq!((a.entity.as_str(), &a.note), ("Example", &None));
        assert_eq!(a.claim.confidence(), Confidence::Medium);
        let text = serde_json::to_string(a).unwrap();
        assert!(!text.contains("some-list") && !text.contains("example.org"));
        // The person's own label stays as they typed it.
        assert_eq!(labels["b"], Some(named(USER_PACK_ID)));
        assert_eq!(labels["c"], None);
    }
}
