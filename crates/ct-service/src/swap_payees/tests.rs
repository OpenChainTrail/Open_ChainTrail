use super::*;
use crate::views::AccountTraceView;
use ct_core::Chain;

const ROUTER: &str = "TCFNp179Lg46D16zKoumd4Poa2WFFdtqYj";

fn txs() -> BTreeMap<String, AccountTx> {
    let path = format!(
        "{}/tests/fixtures/swap_payees/sunswap-24.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn demo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/ui/fixtures/tron_trace_in_part.json")
}

fn view() -> AccountTraceView {
    serde_json::from_slice(&std::fs::read(demo()).unwrap()).unwrap()
}

fn tron(a: &str) -> Address {
    Address::parse(Chain::Tron, a).unwrap()
}

/// The recorded trace of a payment on Tron: 24 swaps at SunSwap paid the TRX to another address
/// than the one that gave the USDT. The UI's demo holds what this code gives
/// (`CT_WRITE_UI_FIXTURES=1` writes it).
#[test]
fn the_other_coin_of_a_swap_is_followed_to_who_got_it() {
    let v = view();
    let found = found(&ct_trace::NoLabels, &v.report, &txs());
    let all: usize = found.iter().map(|p| p.paid.len()).sum();
    assert_eq!(all, 24, "{found:?}");
    assert_eq!(found.len(), 4);
    let most = found.iter().max_by_key(|p| p.paid.len()).unwrap();
    assert!(most.address.starts_with("TAHEH1oj"), "{}", most.address);
    assert_eq!(most.paid.len(), 14);
    for p in &found {
        assert_eq!(p.contract, ROUTER);
        assert_eq!((p.asset.symbol.as_str(), &p.asset.contract), ("TRX", &None));
        assert_eq!(p.amount, p.paid.iter().map(|x| x.amount).sum::<u128>());
        assert!(p.paid.iter().all(|x| x.share > 0 && x.share <= x.amount));
        for l in &p.leads {
            let l = &v.report.leads[*l as usize];
            assert_eq!(l.address.as_ref().unwrap().as_str(), ROUTER);
        }
    }
    let now = serde_json::to_value(&found).unwrap();
    let text = std::fs::read_to_string(demo()).unwrap();
    let mut kept: serde_json::Value = serde_json::from_str(&text).unwrap();
    if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
        kept["swap_payees"] = now.clone();
        let text = serde_json::to_string(&kept).unwrap() + "\n";
        std::fs::write(demo(), text).unwrap();
    }
    assert_eq!(kept["swap_payees"], now, "CT_WRITE_UI_FIXTURES=1 writes it");
}

/// Amounts of coins with 18 decimals, and a payment the trace followed in two parts.
#[test]
fn the_traced_share_holds_for_amounts_of_any_size_and_in_parts() {
    let v = view();
    let whole = found(&ct_trace::NoLabels, &v.report, &txs());
    let by = 10u128.pow(12);
    let mut big = v.report.clone();
    for f in &mut big.flows {
        (f.amount, f.transfer_amount) = (f.amount * by, f.transfer_amount * by);
    }
    let mut paid = txs();
    for t in paid.values_mut().flat_map(|t| &mut t.transfers) {
        t.amount.raw *= by;
    }
    let grown = found(&ct_trace::NoLabels, &big, &paid);
    assert_eq!(grown.len(), whole.len());
    for (g, w) in grown.iter().zip(&whole) {
        for (g, w) in g.paid.iter().zip(&w.paid) {
            assert_eq!(g.share / by, w.share);
        }
    }
    let mut parts = v.report.clone();
    for i in 0..parts.flows.len() {
        let mut rest = parts.flows[i].clone();
        rest.amount /= 2;
        parts.flows[i].amount -= rest.amount;
        parts.flows.push(rest);
    }
    for (p, w) in found(&ct_trace::NoLabels, &parts, &txs())
        .iter()
        .zip(&whole)
    {
        for (p, w) in p.paid.iter().zip(&w.paid) {
            assert!(w.share - p.share <= 1, "{} {}", p.share, w.share);
        }
    }
}

#[test]
fn a_backward_trace_and_an_unread_transaction_say_nothing() {
    let mut v = view();
    assert!(found(&ct_trace::NoLabels, &v.report, &BTreeMap::new()).is_empty());
    v.report.direction = Direction::Backward;
    assert!(found(&ct_trace::NoLabels, &v.report, &txs()).is_empty());
}

/// One swap's transaction, with who gave, what it gave, and who got the other coin.
fn swap() -> (AccountTx, Address, Asset, Address) {
    let tx = txs()
        .into_values()
        .min_by_key(|t| t.transfers.len())
        .unwrap();
    let v = view();
    let f = (v.report.flows.iter())
        .find(|f| f.tx_hash == tx.hash && f.to.as_str() == ROUTER)
        .unwrap();
    let (payee, _, _) = paid_other(&tx, &f.from, &f.to, &f.asset).unwrap();
    (tx, f.from.clone(), f.asset.clone(), payee)
}

#[test]
fn only_one_address_that_gives_nothing_is_the_one_paid() {
    let (tx, from, gave, payee) = swap();
    let paid = |tx: &AccountTx| paid_other(tx, &from, &tron(ROUTER), &gave).map(|p| p.0);
    assert_eq!(paid(&tx), Some(payee.clone()));
    let at = (tx.transfers.iter())
        .position(|t| t.to == payee && t.asset.contract != gave.contract)
        .unwrap();
    let change = |f: &dyn Fn(&mut AccountTx)| {
        let mut other = tx.clone();
        f(&mut other);
        paid(&other)
    };
    // It failed, or paid the sender or the contract itself.
    assert_eq!(change(&|t| t.success = false), None);
    assert_eq!(change(&|t| t.transfers[at].to = from.clone()), None);
    assert_eq!(change(&|t| t.transfers[at].to = tron(ROUTER)), None);
    // Coins that are gone reached nobody.
    let nobody = tron("T9yD14Nj9j7xAB4dbGeiX9h8unkKHxuWwb");
    assert_eq!(change(&|t| t.transfers[at].to = nobody.clone()), None);
    // An address that gives coins in the same transaction is part of the swap, a pool.
    let gives = |t: &mut AccountTx| {
        let mut back = t.transfers[at].clone();
        std::mem::swap(&mut back.from, &mut back.to);
        t.transfers.push(back);
    };
    assert_eq!(change(&gives), None);
    // A second address with a fee's part leaves the first; with more, neither is named.
    let with_part = |per_mille: u128| {
        change(&|t| {
            let mut fee = t.transfers[at].clone();
            fee.to = tron("TJsbXVMk4iMCUdiYwjDbnWE6vgfWYn6unX");
            let raw = fee.amount.raw;
            fee.amount.raw = raw * per_mille / 1000;
            t.transfers[at].amount.raw = raw - fee.amount.raw;
            t.transfers.push(fee);
        })
    };
    assert_eq!(with_part(99), Some(payee.clone()));
    assert_eq!(with_part(101), None);
    // The other coin in two assets, however little of one: which it was made for cannot be said.
    let usdt = tron("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");
    let two = |t: &mut AccountTx| {
        let mut more = t.transfers[at].clone();
        more.asset.contract = Some(tron("TNUC9Qb1rRpS5CbWLmNMxXBjyFoydXjWFR"));
        assert_ne!(more.asset.contract, Some(usdt.clone()));
        more.amount.raw = 1;
        t.transfers.push(more);
    };
    assert_eq!(change(&two), None);
}
