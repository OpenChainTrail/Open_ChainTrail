//! What two wallets on an account chain (Ethereum, its rollups, Tron) did with each other
//! (ADR-0115): who paid whom, and whom several of them paid.
//!
//! One sign joins wallets (ADR-0121): on Tron an account can hand its signing rights to another
//! key, and one key that signed for two accounts controlled both. Everything else is Low, and
//! said as dealings, not as one owner: on Ethereum one address is one key, and that one wallet
//! gave the other its first ether is only often one owner.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{AccountSummary, Address, Asset, SignedTx, Transfer, TransferKind};

/// A wallet with more transactions or transfers than this opens wallets for strangers, as an
/// exchange or a faucet does: that it gave one its first ether says nothing.
pub const CONNECT_GIVER_MAX_TXS: u64 = 1_000;
/// The same for one with more than this many a day, on the days it did anything.
pub const CONNECT_GIVER_MAX_PER_DAY: usize = 8;

/// A key and the accounts it signed for, with their transactions, oldest first.
pub type Signer = (Address, BTreeMap<Address, BTreeSet<(u64, String)>>);

/// Every key that signed for two or more of the accounts.
pub fn one_key(signed: &BTreeMap<Address, Vec<SignedTx>>) -> Vec<Signer> {
    let mut keys: BTreeMap<Address, BTreeMap<Address, BTreeSet<(u64, String)>>> = BTreeMap::new();
    for (account, txs) in signed {
        for t in txs {
            let of = keys.entry(t.key.clone()).or_default();
            let txs = of.entry(account.clone()).or_default();
            txs.insert((t.time, t.tx_hash.clone()));
        }
    }
    keys.retain(|_, accounts| accounts.len() > 1);
    keys.into_iter().collect()
}

/// The transaction that gave `wallet` its first ether, of a history that begins at its first
/// movement. Ether a contract sent is not read; a wallet that paid somebody before had ether
/// from where this does not see, so it has no first payment to tell.
pub fn first_ether<'a>(wallet: &Address, oldest_first: &'a [Transfer]) -> Option<&'a Transfer> {
    let first = oldest_first.iter().find(|t| {
        t.kind == TransferKind::Native && t.asset.is_native() && t.amount.raw > 0 && t.from != t.to
    })?;
    (first.to == *wallet).then_some(first)
}

/// Whether a wallet is too busy for a first ether from it to say anything, by its counts and the
/// transfers read of it.
pub fn busy_giver(summary: &AccountSummary, read: &[Transfer]) -> bool {
    let seen: Vec<&Transfer> = read.iter().filter(|t| counts(t)).collect();
    let days: BTreeSet<u64> = seen.iter().map(|t| t.time / 86_400).collect();
    summary.tx_count.max(summary.token_transfer_count) > CONNECT_GIVER_MAX_TXS
        || seen.len() > days.len() * CONNECT_GIVER_MAX_PER_DAY
}

/// Transfers that say who dealt with whom: of the chain's coin or a token whose contract is the
/// issuer's own, and of more than nothing. Anyone can write a token whose record names a payer
/// who never paid, and a transfer of nothing can be sent in anyone's name.
pub fn counts(t: &Transfer) -> bool {
    let known = |c: &Address| Asset::well_known(c).is_some();
    t.amount.raw > 0 && t.from != t.to && t.asset.contract.as_ref().is_none_or(known)
}

/// The dealings among `wallets`, by the transfers read of them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Dealings {
    /// (payer, paid) among the wallets, with the transactions (time, hash).
    pub paid: BTreeMap<(Address, Address), BTreeSet<(u64, String)>>,
    /// Every other address one of them paid: by which, in which transactions.
    pub paid_out: BTreeMap<Address, BTreeMap<Address, BTreeSet<(u64, String)>>>,
    /// Every other address that paid one of them: which.
    pub paid_by: BTreeMap<Address, BTreeSet<Address>>,
}

pub fn dealings<'a>(
    wallets: &BTreeSet<Address>,
    transfers: impl IntoIterator<Item = &'a Transfer>,
) -> Dealings {
    let mut out = Dealings::default();
    for t in transfers.into_iter().filter(|t| counts(t)) {
        let tx = (t.time, t.tx_hash.clone());
        match (wallets.contains(&t.from), wallets.contains(&t.to)) {
            (true, true) => {
                let pair = (t.from.clone(), t.to.clone());
                out.paid.entry(pair).or_default().insert(tx);
            }
            (true, false) => {
                let by = out.paid_out.entry(t.to.clone()).or_default();
                by.entry(t.from.clone()).or_default().insert(tx);
            }
            (false, true) => {
                let of = out.paid_by.entry(t.from.clone()).or_default();
                of.insert(t.to.clone());
            }
            (false, false) => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use ct_core::{Amount, Chain, TransferKind};

    use super::*;

    fn at(n: u8) -> Address {
        Address::parse(Chain::Ethereum, &format!("0x{n:040x}")).unwrap()
    }

    fn sent(n: u32, from: u8, to: u8, asset: Asset, raw: u128) -> Transfer {
        Transfer {
            tx_hash: format!("0x{n:064x}"),
            index: 0,
            block_height: n.into(),
            tx_index: 0,
            time: n.into(),
            from: at(from),
            to: at(to),
            amount: Amount::new(raw, asset.decimals),
            asset,
            kind: TransferKind::Native,
        }
    }

    #[test]
    fn a_key_counts_where_it_signed_for_two_accounts() {
        let by = |n: u32, key: u8| SignedTx {
            time: n.into(),
            tx_hash: format!("{n:064x}"),
            key: at(key),
        };
        let signed = BTreeMap::from([
            (at(1), vec![by(3, 1), by(1, 1)]),
            (at(2), vec![by(2, 1), by(4, 7)]), // handed its rights to 1's key, for a time
            (at(3), vec![by(5, 3)]),
        ]);
        let found = one_key(&signed);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, at(1));
        assert_eq!(found[0].1.keys().collect::<Vec<_>>(), [&at(1), &at(2)]);
        assert_eq!(found[0].1[&at(1)].first().unwrap().0, 1);
        assert!(one_key(&BTreeMap::from([(at(1), vec![by(1, 1), by(2, 7)])])).is_empty());
    }

    #[test]
    fn the_first_ether_is_a_payment_by_a_wallet_that_is_not_busy() {
        let eth = || Asset::native(Chain::Ethereum);
        let mut list = vec![
            sent(1, 4, 1, eth(), 0),
            sent(2, 5, 1, eth(), 5),
            sent(3, 1, 6, eth(), 1),
            sent(4, 7, 1, eth(), 9),
        ];
        assert_eq!(first_ether(&at(1), &list).unwrap().from, at(5));
        list[1].kind = TransferKind::Internal; // then 1 paid 6 with ether not seen coming in
        assert_eq!(first_ether(&at(1), &list), None);
        list.remove(2);
        assert_eq!(first_ether(&at(1), &list).unwrap().from, at(7));
        assert_eq!(first_ether(&at(5), &list), None);

        let summary = |tx_count| AccountSummary {
            address: at(5),
            is_contract: false,
            contract_name: None,
            contract_name_source: None,
            code_hash: None,
            tx_count,
            token_transfer_count: 0,
            tx_count_at_least: false,
            token_transfer_count_at_least: false,
            balance: 0,
            first_seen: None,
            last_seen: None,
        };
        let day = |n: u32| -> Vec<Transfer> { (1..=n).map(|i| sent(i, 5, 1, eth(), 1)).collect() };
        assert!(!busy_giver(&summary(CONNECT_GIVER_MAX_TXS), &day(8)));
        assert!(busy_giver(&summary(CONNECT_GIVER_MAX_TXS + 1), &day(1)));
        assert!(busy_giver(&summary(9), &day(9)));
    }

    #[test]
    fn dealings_among_the_wallets_and_with_others_are_told_apart() {
        let eth = || Asset::native(Chain::Ethereum);
        let known = Asset::well_known_tokens()
            .into_iter()
            .find(|a| {
                a.contract
                    .as_ref()
                    .is_some_and(|c| c.chain() == Chain::Ethereum)
            })
            .unwrap();
        let fake = Asset::token(Chain::Ethereum, at(99), &known.symbol, known.decimals);
        let list = [
            sent(1, 1, 2, eth(), 5),
            sent(1, 1, 2, eth(), 5), // the same payment, read from both histories
            sent(2, 1, 9, known.clone(), 7),
            sent(3, 2, 9, eth(), 7),
            sent(4, 8, 1, eth(), 7),
            sent(5, 2, 1, fake, 1_000), // a made-up token names a payer who never paid
            sent(6, 2, 1, known, 0),    // nothing moved: anyone can send that in his name
        ];
        let d = dealings(&BTreeSet::from([at(1), at(2)]), &list);
        assert_eq!(d.paid.len(), 1);
        assert_eq!(d.paid[&(at(1), at(2))].len(), 1);
        assert_eq!(d.paid_out[&at(9)].len(), 2);
        assert_eq!(d.paid_by[&at(8)], BTreeSet::from([at(1)]));
    }
}
