//! What "possibly an address at a named exchange" (TRACING.md §4.7, ADR-0100) was measured
//! on, recomputed offline: Tron wallets whose holder a source states, each with the first
//! page of its USDT history as the app's reader gave it on 2026-12-21 and 2026-12-22
//! (`examples/name_eval.rs`) and the built-in labels of its counterparties as they were then.
//!
//! Two samples. `busy`: busy wallets (1,000 movements or more) that exchanges list as their
//! own, and busy wallets a sanctions list, a court record or a bridge names as another
//! party's, split in two halves by a hash before any was read. `documents`: addresses court
//! records name as deposit addresses at an exchange, and addresses court records and public
//! theft notes name as a party's own wallets; the rule was fixed before this sample was read.
//! Addresses no label names are kept as `u1`, `u2`, … per wallet.

use std::collections::BTreeMap;
use std::io::Read;

use ct_core::{Confidence, EntityCategory};
use ct_heuristics::pays_into::{PaymentOut, WalletLabel, listed_wallet_of, pays_into};
use serde::Deserialize;

#[derive(Deserialize)]
struct Label {
    entity: String,
    category: EntityCategory,
    confidence: Confidence,
    role: Option<String>,
}

#[derive(Deserialize)]
struct Wallet {
    sample: String,
    half: String,
    set: String,
    truth: String,
    kind: String,
    /// `[1 received | 0 paid out, other address, amount]`, oldest first.
    rows: Vec<(u8, String, String)>,
    labels: BTreeMap<String, Vec<Label>>,
}

#[derive(Deserialize)]
struct Corpus {
    wallets: Vec<Wallet>,
}

fn corpus() -> Corpus {
    let path = format!(
        "{}/tests/named_service/tron.json.gz",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap())
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

impl Wallet {
    fn listed(&self, other: &str) -> Option<&str> {
        let labels: Vec<WalletLabel<'_>> = self
            .labels
            .get(other)
            .map(|l| {
                l.iter()
                    .map(|l| WalletLabel {
                        entity: &l.entity,
                        category: l.category,
                        confidence: l.confidence,
                        role: l.role.as_deref(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        listed_wallet_of(&labels)
    }

    /// The rule as built: the exchange whose listed wallets the payments out go to.
    fn named(&self) -> Option<String> {
        let out: Vec<PaymentOut<'_>> = self
            .rows
            .iter()
            .filter(|r| r.0 == 0)
            .map(|r| PaymentOut {
                amount: r.2.parse().unwrap(),
                to: &r.1,
                listed: self.listed(&r.1),
            })
            .collect();
        pays_into(&out).map(|f| f.entity)
    }

    /// The rule that was not built (ADR-0100): the one exchange whose labelled addresses,
    /// deposit addresses included, hold half or more of everything on the page, received
    /// and paid out together.
    fn named_by_everything_moved(&self) -> Option<String> {
        let mut total: u128 = 0;
        let mut by: BTreeMap<String, u128> = BTreeMap::new();
        for (_, other, amount) in &self.rows {
            let amount: u128 = amount.parse().unwrap();
            total += amount;
            let mut entities: Vec<&str> = self
                .labels
                .get(other)
                .into_iter()
                .flatten()
                .filter(|l| {
                    l.category == EntityCategory::Exchange && l.confidence >= Confidence::Medium
                })
                .map(|l| l.entity.as_str())
                .collect();
            entities.sort_unstable();
            entities.dedup();
            if let [one] = entities.as_slice() {
                *by.entry(one.to_string()).or_default() += amount;
            }
        }
        by.into_iter()
            .find(|(_, a)| total > 0 && a * 2 >= total)
            .map(|(e, _)| e)
    }
}

/// (named as the source says, named otherwise, not named).
fn count<'a>(
    wallets: impl Iterator<Item = &'a Wallet>,
    rule: impl Fn(&Wallet) -> Option<String>,
) -> (usize, usize, usize) {
    let mut c = (0, 0, 0);
    for w in wallets {
        match rule(w) {
            Some(e) if e == w.truth => c.0 += 1,
            Some(_) => c.1 += 1,
            None => c.2 += 1,
        }
    }
    c
}

fn at_exchange(w: &Wallet) -> bool {
    w.kind == "exchange" || w.kind == "deposit address at the exchange"
}

#[test]
fn deposit_addresses_court_records_name_are_named_and_a_partys_own_wallets_are_not() {
    let c = corpus();
    let documents = || c.wallets.iter().filter(|w| w.sample == "documents");
    // 27 addresses court records call a deposit address at Binance, OKX, KuCoin or Kraken.
    assert_eq!(
        count(documents().filter(|w| at_exchange(w)), Wallet::named),
        (26, 0, 1)
    );
    // Of them, the four whose label was not admitted by a ledger test of this kind
    // (`court-exchange-wallets`; ADR-0044's addendum admits `court-order-deposits` by one).
    assert_eq!(
        count(
            documents().filter(|w| at_exchange(w) && w.set == "court-exchange-wallets"),
            Wallet::named
        ),
        (3, 0, 1)
    );
    // 40 addresses a court record or public theft notes call a party's own: none is named.
    let own = || documents().filter(|w| !at_exchange(w));
    assert_eq!(own().count(), 40);
    assert!(own().all(|w| w.named().is_none()));
    // Twelve of them made the three payments out the rule asks for at the least.
    assert_eq!(
        own()
            .filter(|w| w.rows.iter().filter(|r| r.0 == 0 && r.2 != "0").count() >= 3)
            .count(),
        12
    );
}

#[test]
fn of_busy_wallets_exchanges_list_few_are_named_and_none_wrongly() {
    let c = corpus();
    let busy = || c.wallets.iter().filter(|w| w.sample == "busy");
    assert_eq!(
        count(busy().filter(|w| at_exchange(w)), Wallet::named),
        (5, 0, 64)
    );
    // Busy wallets a sanctions list, a court record or a bridge names as another party's:
    // seven are named, each a sanctioned person's address whose every payment on the page
    // went to one exchange's listed wallets. The list says whose funds; it does not say
    // where the address is held, so these are neither right nor wrong here (ADR-0100).
    let named: Vec<(&str, String)> = busy()
        .filter(|w| !at_exchange(w))
        .filter_map(|w| w.named().map(|e| (w.set.as_str(), e)))
        .collect();
    assert_eq!(busy().filter(|w| !at_exchange(w)).count(), 67);
    assert_eq!(named.len(), 7, "{named:?}");
    assert!(named.iter().all(|(set, _)| *set == "ofac-sdn"));
}

#[test]
fn counting_everything_a_wallet_moves_names_other_parties_wallets() {
    // The rule first proposed, designed on one half and read on the other.
    let c = corpus();
    let half = |h: &'static str| {
        c.wallets
            .iter()
            .filter(move |w| w.sample == "busy" && w.half == h)
    };
    let rule = Wallet::named_by_everything_moved;
    assert_eq!(
        count(half("design").filter(|w| at_exchange(w)), rule),
        (22, 0, 17)
    );
    assert_eq!(
        count(half("design").filter(|w| !at_exchange(w)), rule),
        (0, 0, 38)
    );
    assert_eq!(
        count(half("held-out").filter(|w| at_exchange(w)), rule),
        (12, 0, 18)
    );
    // Held out: four wallets of sanctioned persons are named as Binance, OKX or Bybit; two
    // of them only received from the exchange's wallets, as its customers do.
    assert_eq!(
        count(half("held-out").filter(|w| !at_exchange(w)), rule),
        (0, 4, 25)
    );
}
