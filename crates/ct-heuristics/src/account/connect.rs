//! What two wallets on an account chain (Ethereum, its rollups, Tron) did with each other
//! (ADR-0115): who paid whom, and whom several of them paid.
//!
//! Nothing here joins wallets. On these chains one address is one key, so no transaction takes
//! two keys the way a shared Bitcoin spend does, and no other sign has been measured yet. What
//! is found is Low, and said as dealings, not as one owner.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Address, Asset, Transfer};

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
