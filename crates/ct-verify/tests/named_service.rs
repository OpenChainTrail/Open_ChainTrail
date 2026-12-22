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
    /// The label is from a list the exchange publishes itself (kept in the Bitcoin sample).
    #[serde(default)]
    published: bool,
}

#[derive(Deserialize)]
struct Wallet {
    sample: String,
    half: String,
    set: String,
    truth: String,
    kind: String,
    /// The asset whose history the rows are (the Ethereum sample: `ETH` or `USDT`).
    #[serde(default)]
    asset: String,
    /// 1,000 transactions sent or more (the Ethereum sample).
    #[serde(default)]
    busy: bool,
    /// `[1 received | 0 paid out, other address, amount]`, oldest first.
    rows: Vec<(u8, String, String)>,
    labels: BTreeMap<String, Vec<Label>>,
}

#[derive(Deserialize)]
struct Corpus {
    wallets: Vec<Wallet>,
}

fn corpus() -> Corpus {
    corpus_of("tron")
}

fn corpus_of(name: &str) -> Corpus {
    let path = format!(
        "{}/tests/named_service/{name}.json.gz",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap())
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

impl Wallet {
    /// [`listed_wallet_of`] by the labels kept; `published`: by those of the exchanges' own
    /// lists only, as the Bitcoin note counts them.
    fn listed_by(&self, other: &str, published: bool) -> Option<&str> {
        let labels: Vec<WalletLabel<'_>> = self
            .labels
            .get(other)
            .map(|l| {
                l.iter()
                    .filter(|l| !published || l.published)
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
        self.named_by(false)
    }

    fn named_by(&self, published: bool) -> Option<String> {
        let out: Vec<PaymentOut<'_>> = self
            .rows
            .iter()
            .filter(|r| r.0 == 0)
            .map(|r| PaymentOut {
                amount: r.2.parse().unwrap(),
                to: &r.1,
                listed: self.listed_by(&r.1, published),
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

// ---- Ethereum (ADR-0100, addendum of 2026-12-22) ----------------------------------------
//
// `tests/named_service/ethereum.json.gz`: addresses drawn by a hash before any was read, each
// with the first page of its ether history and of its USDT history through the app's reader
// on 2026-12-22, labels as built in that day. Sample `whole`: 89 addresses whose Etherscan
// name tag has the word "deposit" (Binance 40, Bitget 40, seven more services 9), and 78 addresses a sanctions list, a
// court record, a notice or public theft notes give to another party, every one read. Sample
// `busy`: of the addresses drawn after those, only the busy ones.

fn paid_out(w: &Wallet) -> usize {
    w.rows.iter().filter(|r| r.0 == 0 && r.2 != "0").count()
}

#[test]
fn on_ethereum_tagged_deposit_addresses_are_named_rightly_or_not_at_all() {
    let c = corpus_of("ethereum");
    let deposits = |asset: &'static str| {
        c.wallets.iter().filter(move |w| {
            w.sample == "whole" && w.asset == asset && w.kind == "deposit address at the exchange"
        })
    };
    assert_eq!(deposits("ETH").count(), 89);
    assert_eq!(deposits("USDT").count(), 89);
    // With three payments out or more: ether 52, USDT 10.
    assert_eq!(deposits("ETH").filter(|w| paid_out(w) >= 3).count(), 52);
    assert_eq!(deposits("USDT").filter(|w| paid_out(w) >= 3).count(), 10);
    // (named as the tag says, named otherwise, not named).
    assert_eq!(count(deposits("ETH"), Wallet::named), (20, 0, 69));
    assert_eq!(count(deposits("USDT"), Wallet::named), (10, 0, 79));
    // The eight busy ones are exchanges' paying wallets that carry a deposit tag: they pay
    // customers no label names, and none is named.
    assert_eq!(
        count(deposits("ETH").filter(|w| w.busy), Wallet::named),
        (0, 0, 8)
    );
    // Two exchanges fill the named rows.
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for w in deposits("ETH").chain(deposits("USDT")) {
        if w.named().is_some() {
            *by.entry(w.truth.as_str()).or_default() += 1;
        }
    }
    assert_eq!(by, BTreeMap::from([("Binance", 8), ("Bitget", 22)]));
}

#[test]
fn on_ethereum_a_wallet_number_after_the_name_is_what_kept_binance_unnamed() {
    // "Binance" in the exchange's own list and "Binance 14" in a third party's tags of the
    // same wallet are one exchange (`without_wallet_number`). Compared letter for letter, as
    // the rule was first built, the wallet counted as two exchanges' and so as nobody's.
    let c = corpus_of("ethereum");
    let exact = |w: &Wallet| -> Option<String> {
        let listed = |other: &str| -> Option<String> {
            let mut entity: Option<&str> = None;
            for l in w.labels.get(other)? {
                if l.category != EntityCategory::Exchange || l.confidence < Confidence::Medium {
                    continue;
                }
                if l.role
                    .as_deref()
                    .is_some_and(|r| r.to_ascii_lowercase().contains("deposit address"))
                {
                    return None;
                }
                match entity {
                    None => entity = Some(l.entity.trim()),
                    Some(e) if e == l.entity.trim() => {}
                    _ => return None,
                }
            }
            entity.map(str::to_string)
        };
        let names: Vec<Option<String>> = w.rows.iter().map(|r| listed(&r.1)).collect();
        let out: Vec<PaymentOut<'_>> = w
            .rows
            .iter()
            .zip(&names)
            .filter(|(r, _)| r.0 == 0)
            .map(|(r, n)| PaymentOut {
                amount: r.2.parse().unwrap(),
                to: &r.1,
                listed: n.as_deref(),
            })
            .collect();
        pays_into(&out).map(|f| f.entity)
    };
    let deposits = || {
        c.wallets
            .iter()
            .filter(|w| w.sample == "whole" && w.kind == "deposit address at the exchange")
    };
    assert_eq!(count(deposits(), exact), (22, 0, 156));
    assert_eq!(count(deposits(), Wallet::named), (30, 0, 148));
}

#[test]
fn on_ethereum_other_parties_wallets_named_are_sanctioned_addresses_that_pay_one_exchange() {
    let c = corpus_of("ethereum");
    let others = |sample: &'static str| {
        c.wallets
            .iter()
            .filter(move |w| w.sample == sample && w.kind == "other party")
    };
    // 78 addresses, both assets; three pages were not read (an error of the reader's).
    assert_eq!(others("whole").count(), 151);
    assert_eq!(others("whole").filter(|w| paid_out(w) >= 3).count(), 54);
    let named: Vec<(&str, &str, String)> = others("whole")
        .chain(others("busy"))
        .filter_map(|w| w.named().map(|e| (w.set.as_str(), w.asset.as_str(), e)))
        .collect();
    // Four addresses of a sanctions list (three of them on both assets), each with every
    // payment on the page going to Binance's listed wallets. The list says whose funds they
    // are, not where the address is held: neither right nor wrong, as on Tron.
    assert_eq!(named.len(), 7, "{named:?}");
    assert!(
        named
            .iter()
            .all(|(set, _, e)| *set == "ofac-sdn" && e == "Binance")
    );
    // Addresses of sampled payments' recipients that are busy and that no label names: one
    // of two is named on both assets.
    let ends: Vec<Option<String>> = c
        .wallets
        .iter()
        .filter(|w| w.sample == "busy" && w.kind == "not stated")
        .map(Wallet::named)
        .collect();
    assert_eq!(ends.len(), 4);
    assert_eq!(ends.iter().flatten().count(), 2);
}

// ---- Bitcoin (ADR-0100, "Bitcoin: measured, not built") --------------------------------

/// One input of a paying transaction that a label of an exchange names: `[pN, exchanges, packs]`.
type NamedInput = (String, Vec<String>, Vec<String>);

#[derive(Deserialize)]
struct BtcWallet {
    half: String,
    /// The exchange that lists it (as the labels' names are compared), or the other party.
    truth: String,
    exchange: bool,
    /// `[paid to the address, all outputs, named inputs]` per transaction that pays it.
    pays: Vec<(u64, u64, Vec<NamedInput>)>,
}

#[derive(Deserialize)]
struct BtcCorpus {
    wallets: Vec<BtcWallet>,
}

fn btc_corpus() -> BtcCorpus {
    let path = format!(
        "{}/tests/named_service/bitcoin.json.gz",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap())
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

impl BtcWallet {
    /// "Who pays it": ten or more distinct input addresses one exchange's labels name, nine
    /// tenths or more of all the named ones.
    fn named_by_payers(&self) -> Option<String> {
        let mut by: BTreeMap<&str, std::collections::BTreeSet<&str>> = BTreeMap::new();
        let mut all = std::collections::BTreeSet::new();
        for (_, _, inputs) in &self.pays {
            for (id, exchanges, _) in inputs {
                all.insert(id.as_str());
                for e in exchanges {
                    by.entry(e).or_default().insert(id);
                }
            }
        }
        by.into_iter()
            .find(|(_, v)| v.len() >= 10 && v.len() * 10 >= all.len() * 9)
            .map(|(e, _)| e.to_string())
    }

    /// "Swept into it": three or more paying transactions whose named inputs all name one
    /// exchange and that pay nine tenths or more of their outputs to the address, and none
    /// such from another exchange. With the packs that named the inputs.
    fn named_by_sweeps(&self) -> Option<(String, Vec<String>)> {
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        let mut packs = std::collections::BTreeSet::new();
        for (to, out, inputs) in &self.pays {
            let mut exchanges: Vec<&str> = inputs
                .iter()
                .flat_map(|i| i.1.iter().map(String::as_str))
                .collect();
            exchanges.sort_unstable();
            exchanges.dedup();
            if let [one] = exchanges.as_slice()
                && *out > 0
                && u128::from(*to) * 10 >= u128::from(*out) * 9
            {
                *by.entry(one).or_default() += 1;
                packs.extend(inputs.iter().flat_map(|i| i.2.iter().cloned()));
            }
        }
        match by.into_iter().collect::<Vec<_>>().as_slice() {
            [(e, n)] if *n >= 3 => Some((e.to_string(), packs.into_iter().collect())),
            _ => None,
        }
    }
}

fn btc_count<'a>(
    wallets: impl Iterator<Item = &'a BtcWallet>,
    rule: impl Fn(&BtcWallet) -> Option<String>,
) -> (usize, usize, usize) {
    let mut c = (0, 0, 0);
    for w in wallets {
        match rule(w) {
            Some(e) if w.exchange && e == w.truth => c.0 += 1,
            Some(_) => c.1 += 1,
            None => c.2 += 1,
        }
    }
    c
}

#[test]
fn on_bitcoin_who_pays_an_address_names_the_exchange_its_holder_withdrew_from() {
    let c = btc_corpus();
    let part = |half: &'static str, exchange: bool| {
        c.wallets
            .iter()
            .filter(move |w| w.half == half && w.exchange == exchange)
    };
    let payers = BtcWallet::named_by_payers;
    // Design half: a wallet SwissBorg lists is named Kraken, and a sanctioned company's
    // address Bittrex: each was paid by the exchange, as its customers are.
    assert_eq!(btc_count(part("design", true), payers), (3, 1, 141));
    assert_eq!(btc_count(part("design", false), payers), (0, 1, 129));
    assert_eq!(btc_count(part("held-out", true), payers), (4, 0, 162));
    assert_eq!(btc_count(part("held-out", false), payers), (0, 0, 129));
}

#[test]
fn on_bitcoin_sweeps_into_an_address_name_no_other_party_but_rest_on_the_exchanges_own_lists() {
    let c = btc_corpus();
    let part = |half: &'static str, exchange: bool| {
        c.wallets
            .iter()
            .filter(move |w| w.half == half && w.exchange == exchange)
    };
    let sweeps = |w: &BtcWallet| w.named_by_sweeps().map(|n| n.0);
    assert_eq!(btc_count(part("design", true), sweeps), (10, 0, 135));
    assert_eq!(btc_count(part("design", false), sweeps), (0, 0, 130));
    assert_eq!(btc_count(part("held-out", true), sweeps), (9, 0, 157));
    assert_eq!(btc_count(part("held-out", false), sweeps), (0, 0, 129));
    // Of the 19 named, one is named by a source other than the list that states its holder:
    // the others were swept into by addresses of the same list, which shows only that a
    // listed wallet is listed.
    let independent = c
        .wallets
        .iter()
        .filter_map(BtcWallet::named_by_sweeps)
        .filter(|(_, packs)| packs.iter().all(|p| p == "walletexplorer-wallets"))
        .count();
    assert_eq!(independent, 1);
}

// ---- Bitcoin, payments out (ADR-0100, addendum of 2026-12-22: built) -------------------
//
// `bitcoin-pays-into.json.gz`: 849 addresses a built-in label states the holder of, drawn per
// pack in the order of SHA-256 of the address, each with the newest page of its history as
// mempool.space gave it on 2026-12-22. Kept per address: the outputs of confirmed transactions
// that spend from it, to addresses those transactions do not spend from; the exchange labels
// (Medium or above) of the addresses paid, without those of any pack that names the address
// itself; names in lower case without a site ending, OKCoin and OkLink as OKX, Huobi as HTX.
// Payments to addresses without such a label are one row, `unlabelled`, per address.

#[test]
fn on_bitcoin_payments_into_published_wallets_name_no_address_after_another_exchange() {
    let c = corpus_of("bitcoin-pays-into");
    let side = |kind: &'static str| c.wallets.iter().filter(move |w| w.kind == kind);
    let published = |w: &Wallet| w.named_by(true);
    // 568 addresses sources call an exchange's or a service's: 70 are named, each as its
    // source names it.
    assert_eq!(count(side("exchange side"), published), (70, 0, 498));
    // Where the name comes from, by the pack that states the holder. 39 are deposit addresses
    // admitted to their pack by a ledger test of this very kind, and 24 were found by being
    // spent together with a published wallet: neither is independent of the lists. The seven
    // of the other two packs are.
    let by_set = |set: &'static str| {
        side("exchange side")
            .filter(|w| w.set == set && published(w).is_some())
            .count()
    };
    assert_eq!(by_set("court-order-deposits"), 39);
    assert_eq!(by_set("cospend-published-wallets"), 24);
    assert_eq!(by_set("court-exchange-wallets"), 4);
    assert_eq!(by_set("court-order-deposits-unconfirmed"), 3);
    // 281 addresses of other parties (sanctions lists, ransomware and scam sets, court
    // records of a party's property, mining pools, theft notes): four are named, three on a
    // sanctions list and one in a forfeiture record, each paying its whole page into one
    // exchange's published wallets. The list says whose funds they were, not where the
    // address is held: neither right nor wrong here, as on Tron.
    let other: Vec<(&str, String)> = side("other party")
        .filter_map(|w| published(w).map(|e| (w.set.as_str(), e)))
        .collect();
    assert_eq!(side("other party").count(), 281);
    assert_eq!(other.len(), 4, "{other:?}");
    assert!(
        other
            .iter()
            .all(|(set, _)| ["ofac-sdn", "gs-alqaeda-forfeiture"].contains(set))
    );
}

#[test]
fn on_bitcoin_counting_third_party_wallet_names_gives_other_exchanges_names() {
    // Not built: with every exchange label at Medium or above counted, as on Tron. The
    // third-party wallet sets hold customers' deposit addresses without saying so.
    let c = corpus_of("bitcoin-pays-into");
    let side = |kind: &'static str| c.wallets.iter().filter(move |w| w.kind == kind);
    assert_eq!(count(side("exchange side"), Wallet::named), (80, 2, 486));
    assert_eq!(
        side("other party").filter(|w| w.named().is_some()).count(),
        5
    );
}
