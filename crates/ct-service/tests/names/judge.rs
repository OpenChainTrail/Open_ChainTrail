//! How an answer of the app is judged (ADR-0154).
//!
//! Only the money that went through the document's address D counts: the ends at D, and those
//! on a way that left it. Of that money, what ends under a name is set against the name the
//! document gives:
//!
//! - **wrong**: another service's name holds more of it than the right one, however little;
//! - **right**: the right name holds at least half of it;
//! - **no name**: everything else (unnamed ends, a part only, gone past, a limit of the trace);
//! - **not decided**: the money never moved on from D, the trace did not reach D, or a source
//!   failed there.
//!
//! At a person's own wallet only D itself counts: a service's name at D, or on the transaction
//! that spent the coins there, is wrong; money that goes on from there to a service is not.
//! A name said as "possibly" (a Low confidence, a note beside the trace) is counted apart.

use ct_core::{Claim, Confidence, EntityCategory};
use ct_heuristics::pays_into::without_wallet_number;
use ct_trace::{LeadKind, StopReason};
use serde::{Deserialize, Serialize};

use super::{Case, View};

/// Names of one service, a wallet's number left away. A branch that is a company of its own
/// (Binance US) or another product (OKX DEX) is another name.
const SAME: [&[&str]; 10] = [
    &["Huobi (HTX)", "HTX", "Huobi"],
    &["OKX", "OKEx"],
    &["Cash App", "Cash App (Block)"],
    &["Coinbase", "Coinbase Prime"],
    &["BitPay", "BitPay.com"],
    &["Kuna", "Kuna.io"],
    &["FTX", "FTX Exchange"],
    &["MEXC", "Mexc.com", "MEXC: Mexc.com"],
    &["Nexo", "Nexo: Wallet"],
    &["Yolo", "Yolo.com (Coingaming)"],
];

pub fn same_service(a: &str, b: &str) -> bool {
    let is = |x: &str, y: &str| x.eq_ignore_ascii_case(y);
    let (a, b) = (without_wallet_number(a), without_wallet_number(b));
    is(a, b)
        || SAME
            .iter()
            .any(|n| n.iter().any(|x| is(x, a)) && n.iter().any(|x| is(x, b)))
}

/// The service a lead's title names: "Likely Binance (exchange): deposit address" gives
/// "Binance", "Likely service (busy wallet)" nothing. A company's account at another one is the
/// company's: "Nexo's account at Kraken" gives "Nexo", so it is right only where the document says Nexo
/// (ADR-0196).
pub fn name_in(title: &str, category: Option<EntityCategory>) -> Option<String> {
    let category = category.filter(|c| *c != EntityCategory::UnknownService)?;
    let kind = format!(" ({})", category.as_str());
    let t = title
        .strip_prefix("Likely ")
        .or_else(|| title.strip_prefix("Possibly "))
        .unwrap_or(title);
    let name = &t[..t.find(&kind)?];
    let name = name.split_once("'s account at ").map_or(name, |n| n.0);
    (!name.is_empty()).then(|| name.to_string())
}

/// One end of the trace, of either kind of chain.
struct End {
    amount: u128,
    /// The end is at D, or on the transaction that spent D's coins.
    at: bool,
    /// The service it is named after, where it is one's end.
    name: Option<String>,
    weak: bool,
    /// An unnamed service.
    unnamed: bool,
    at_rest: bool,
    failed: Option<String>,
}

fn end(
    kind: &LeadKind,
    title: &str,
    category: Option<EntityCategory>,
    claim: &Claim,
) -> (Option<String>, bool, bool) {
    if *kind != LeadKind::Endpoint {
        return (None, false, false);
    }
    let service = category.is_some_and(|c| c.is_endpoint() && c != EntityCategory::Sanctioned);
    let name = service.then(|| name_in(title, category)).flatten();
    let weak = matches!(
        claim,
        Claim::Inference {
            confidence: Confidence::Low,
            ..
        } | Claim::Attribution {
            confidence: Confidence::Low,
            ..
        }
    );
    let unnamed = service && name.is_none();
    (name, weak, unnamed)
}

fn failure(kind: &LeadKind) -> Option<String> {
    match kind {
        LeadKind::Unexplored { stop } if !stop.is_history_limit() => match stop {
            StopReason::Error(e) => Some(e.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The ends of D's money and what is said beside the trace at the unnamed ones; `None` where
/// the trace did not reach D.
fn ends(case: &Case, receipt: &str, view: &View) -> Option<(Vec<End>, Vec<String>)> {
    let d = case.address();
    let here = |a: &Option<ct_core::Address>| a.as_ref() == Some(&d);
    let mut out = Vec::new();
    let mut picked = Vec::new();
    let reached;
    match view {
        View::Bitcoin(v) => {
            let left: Vec<&str> = v
                .report
                .flows
                .iter()
                .filter(|f| here(&f.from))
                .map(|f| f.txid.as_str())
                .collect();
            reached = v
                .report
                .flows
                .iter()
                .any(|f| here(&f.to) && f.txid == receipt)
                || v.report.leads.iter().any(|l| here(&l.address));
            for (i, l) in v.report.leads.iter().enumerate() {
                let at = here(&l.address) || (here(&l.via) && l.address.is_none());
                if !at && !here(&l.via) && !l.path.iter().any(|t| left.contains(&t.as_str())) {
                    continue;
                }
                let (name, weak, unnamed) = end(&l.kind, &l.title, l.category, &l.claim);
                picked.push(i as u32);
                out.push(End {
                    amount: u128::from(l.amount),
                    at,
                    name,
                    weak,
                    unnamed,
                    at_rest: at && l.kind == LeadKind::AtRest,
                    failed: failure(&l.kind),
                });
            }
        }
        View::Account(v) => {
            let left: Vec<&str> = v
                .report
                .flows
                .iter()
                .filter(|f| f.from == d)
                .map(|f| f.tx_hash.as_str())
                .collect();
            reached = v.report.flows.iter().any(|f| f.to == d)
                || v.report.leads.iter().any(|l| here(&l.address));
            for (i, l) in v.report.leads.iter().enumerate() {
                let at = here(&l.address);
                if !at && !here(&l.via) && !l.path.iter().any(|t| left.contains(&t.as_str())) {
                    continue;
                }
                let (name, weak, unnamed) = end(&l.kind, &l.title, l.category, &l.claim);
                picked.push(i as u32);
                out.push(End {
                    amount: l.seed_equivalent,
                    at,
                    name,
                    weak,
                    unnamed,
                    at_rest: at && l.kind == LeadKind::AtRest,
                    failed: failure(&l.kind),
                });
            }
        }
    }
    let notes = notes(view, &picked);
    reached.then_some((out, notes))
}

/// The services the notes beside a trace name at `leads`: "possibly an address at …".
fn notes(view: &View, leads: &[u32]) -> Vec<String> {
    let mine = |l: &[u32]| l.iter().any(|i| leads.contains(i));
    let mut out: Vec<String> = Vec::new();
    match view {
        View::Bitcoin(v) => {
            let paid = v.pays_into.iter().filter(|n| mine(&n.leads));
            out.extend(paid.map(|n| n.entity.clone()));
            let vaults = v.swap_vaults.iter().filter(|n| mine(&n.leads));
            out.extend(vaults.filter_map(|n| n.network.clone()));
        }
        View::Account(v) => {
            let paid = v.pays_into.iter().filter(|n| mine(&n.leads));
            out.extend(paid.map(|n| n.entity.clone()));
            let fees = v.fee_payer.iter().filter(|n| mine(&n.leads));
            out.extend(fees.map(|n| n.entity.clone()));
        }
    }
    out.sort();
    out.dedup();
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Right,
    Wrong,
    NoName,
    NotDecided,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Judged {
    pub verdict: Verdict,
    /// Services named in the answer, each with its share of D's money in whole thousandths,
    /// the largest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named: Vec<(String, u32)>,
    /// Said only as "possibly", where the verdict is no name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub possibly: Vec<String>,
    /// Why, in a few words, where no name was given or nothing was decided.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

impl Judged {
    pub fn not_decided(why: impl Into<String>) -> Self {
        Judged {
            verdict: Verdict::NotDecided,
            named: Vec::new(),
            possibly: Vec::new(),
            why: why.into(),
        }
    }
}

/// Whole thousandths of `total`.
fn thousandths(part: u128, total: u128) -> u32 {
    let t = part.saturating_mul(1_000).checked_div(total).unwrap_or(0);
    u32::try_from(t).unwrap_or(u32::MAX)
}

pub fn judge(case: &Case, receipt: &str, view: &View) -> Judged {
    let Some((ends, notes)) = ends(case, receipt, view) else {
        return Judged::not_decided("the trace did not reach the address");
    };
    if ends.is_empty() {
        return Judged::not_decided("what reached the address is under the trace's minimum");
    }
    // At a person's own wallet only what is said of the wallet itself counts.
    let counted: Vec<&End> = match case.entity {
        Some(_) => ends.iter().collect(),
        None => ends.iter().filter(|e| e.at).collect(),
    };
    let total: u128 = counted.iter().map(|e| e.amount).sum();
    let mut named: Vec<(String, u128)> = Vec::new();
    let mut possibly = notes;
    for e in &counted {
        let Some(n) = &e.name else { continue };
        if e.weak {
            possibly.push(n.clone());
            continue;
        }
        match named.iter_mut().find(|(x, _)| same_service(x, n)) {
            Some((_, a)) => *a += e.amount,
            None => named.push((n.clone(), e.amount)),
        }
    }
    named.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    possibly.sort();
    possibly.dedup();
    let shares = |named: &[(String, u128)]| -> Vec<(String, u32)> {
        let of = |(n, a): &(String, u128)| (n.clone(), thousandths(*a, total));
        named.iter().map(of).collect()
    };
    let Some(entity) = &case.entity else {
        let verdict = match named.is_empty() {
            true => Verdict::Right,
            false => Verdict::Wrong,
        };
        let taken = counted.iter().any(|e| e.unnamed);
        return Judged {
            verdict,
            named: shares(&named),
            possibly: if taken { possibly } else { Vec::new() },
            why: match (verdict, taken) {
                (Verdict::Right, true) => "taken for a service, not named".into(),
                _ => String::new(),
            },
        };
    };
    let right: u128 = named
        .iter()
        .filter(|(n, _)| same_service(n, entity))
        .map(|(_, a)| a)
        .sum();
    let other = named
        .iter()
        .find(|(n, _)| !same_service(n, entity))
        .map_or(0, |(_, a)| *a);
    let failed: u128 = ends
        .iter()
        .filter(|e| e.failed.is_some())
        .map(|e| e.amount)
        .sum();
    let resting: u128 = ends.iter().filter(|e| e.at_rest).map(|e| e.amount).sum();
    let verdict = if other > right {
        Verdict::Wrong
    } else if right > 0 && right * 2 >= total {
        Verdict::Right
    } else if resting * 2 > total {
        return Judged::not_decided("the money never moved on from the address");
    } else if failed * 2 > total {
        let why = ends.iter().find_map(|e| e.failed.clone());
        return Judged::not_decided(why.unwrap_or_default());
    } else {
        Verdict::NoName
    };
    let why = match verdict {
        Verdict::NoName if right > 0 => "the right name on less than half of it",
        Verdict::NoName if ends.iter().any(|e| e.at && e.unnamed) => {
            "stopped at the address, not named"
        }
        Verdict::NoName if ends.iter().any(|e| e.unnamed) => "went past, to an unnamed service",
        Verdict::NoName => "went past, no service found",
        _ => "",
    };
    Judged {
        verdict,
        named: shares(&named),
        possibly: match verdict {
            Verdict::NoName => possibly,
            _ => Vec::new(),
        },
        why: why.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_gives_the_service_it_names_and_no_other_words() {
        let ex = Some(EntityCategory::Exchange);
        for (title, name) in [
            ("Binance (exchange)", Some("Binance")),
            (
                "Likely Binance (exchange): deposit address",
                Some("Binance"),
            ),
            ("Likely Huobi (HTX) (exchange)", Some("Huobi (HTX)")),
            ("exchange", None),
            (
                "Likely Nexo's account at Kraken (exchange): deposit address",
                Some("Nexo"),
            ),
        ] {
            assert_eq!(name_in(title, ex).as_deref(), name, "{title}");
        }
        let unknown = Some(EntityCategory::UnknownService);
        assert_eq!(name_in("Likely service (busy wallet)", unknown), None);
    }

    #[test]
    fn a_branch_is_another_company_and_a_new_name_is_not() {
        assert!(same_service("HTX", "Huobi (HTX)"));
        assert!(same_service("binance", "Binance"));
        assert!(same_service("Binance 14", "Binance"));
        assert!(!same_service("Binance", "Binance US"));
        assert!(!same_service("Binance", ""));
    }
}
