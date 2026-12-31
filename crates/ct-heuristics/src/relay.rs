//! Following a payment into Relay to what was paid out for it (ADR-0180, TRACING.md §4.14). Which transaction
//! answers the payment is no guess: it carries the payment's own 32-byte number (`ct_core::relay`). What is
//! decided here is only where to look for it, and whom that transaction paid.

use std::collections::BTreeMap;

use ct_core::{Address, Asset, Chain, Transfer};

/// How long before the payment's block the payout may stand, in seconds, where Ethereum is paid on: the
/// service pays out before Ethereum has the payment in a block.
pub const RELAY_BEFORE_ETHEREUM: u64 = 10;
/// The same where a rollup is paid on.
pub const RELAY_BEFORE_ROLLUP: u64 = 2;
/// How long after it, where Ethereum is on either side.
pub const RELAY_AFTER_ETHEREUM: u64 = 36;
/// The same where a rollup is on both.
pub const RELAY_AFTER_ROLLUP: u64 = 6;
/// What reached the payer's own address is one short list on each chain: it is read from this long before.
pub const RELAY_OWN_BEFORE: u64 = 60;
/// Until this long after.
pub const RELAY_OWN_AFTER: u64 = 600;

/// The first and last second in which every transaction on `to` is looked through for the payout of a
/// payment made on `from` at `at`: each second is several blocks to read, so only those most payouts are in.
pub fn relay_window(from: Chain, to: Chain, at: u64) -> (u64, u64) {
    let slow = |c: Chain| c == Chain::Ethereum;
    let before = match (slow(from), from == to) {
        // On one chain the service waits for the payment.
        (_, true) => 0,
        (true, _) => RELAY_BEFORE_ETHEREUM,
        (false, _) => RELAY_BEFORE_ROLLUP,
    };
    let after = if slow(from) || slow(to) {
        RELAY_AFTER_ETHEREUM
    } else {
        RELAY_AFTER_ROLLUP
    };
    (at.saturating_sub(before), at.saturating_add(after))
}

/// Whom a paying transaction, sent by `sender`, paid, and what: whoever only gained in it. The pools a swap
/// goes through give one coin for another and the paying wallet only gives. Where several gained (a pool's or
/// an app's fee), it is the one who paid in (`payer`), if among them; otherwise nobody is named. Where it got
/// a token and some of the chain's coin for its fees, the token is what was paid out.
pub fn relay_payee(
    transfers: &[Transfer],
    sender: &Address,
    payer: &Address,
) -> Option<(Address, Asset, u128)> {
    // In and out, by address and by coin.
    type Moved<'a> = BTreeMap<Option<&'a str>, (u128, u128, &'a Asset)>;
    let mut all: BTreeMap<&Address, Moved<'_>> = BTreeMap::new();
    for t in transfers.iter().filter(|t| t.from != t.to) {
        let coin = t.asset.contract.as_ref().map(Address::as_str);
        for (who, gets) in [(&t.to, true), (&t.from, false)] {
            let of = all.entry(who).or_default();
            let sums = of.entry(coin).or_insert((0, 0, &t.asset));
            let side = if gets { &mut sums.0 } else { &mut sums.1 };
            *side = side.saturating_add(t.amount.raw);
        }
    }
    let hex = |a: &Address| a.as_str().to_ascii_lowercase();
    let nobody = |a: &Address| {
        hex(a)
            .trim_start_matches("0x")
            .bytes()
            .take(24)
            .all(|b| b == b'0')
    };
    all.retain(|who, moved| {
        *who != sender
            && !nobody(who)
            && moved.values().all(|(got, gave, _)| got >= gave)
            && moved.values().any(|(got, gave, _)| got > gave)
    });
    // One person has the same address on every one of these chains.
    let own = all.iter().find(|(who, _)| hex(who) == hex(payer));
    let one = own.or_else(|| all.iter().next().filter(|_| all.len() == 1));
    let (who, moved) = one?;
    let gained = |token: bool| {
        let mut of = moved
            .iter()
            .filter(|(c, (got, gave, _))| c.is_some() == token && got > gave);
        let first = of.next().map(|(_, (got, gave, a))| (got - gave, *a));
        (first, of.next().is_some())
    };
    let (amount, asset) = match gained(true) {
        (Some(token), false) => token,
        (Some(_), true) => return None,
        (None, _) => gained(false).0?,
    };
    Some(((*who).clone(), asset.clone(), amount))
}

#[cfg(test)]
mod tests {
    use ct_core::{Amount, TransferKind};

    use super::*;

    fn who(n: u8) -> Address {
        Address::parse(Chain::Base, &format!("0x{}", format!("{n:02x}").repeat(20))).unwrap()
    }

    fn token(n: u8) -> Asset {
        Asset {
            chain: Chain::Base,
            contract: Some(who(n)),
            symbol: "USDC".into(),
            decimals: 6,
        }
    }

    fn pays(from: u8, to: u8, asset: &Asset, raw: u128) -> Transfer {
        Transfer {
            tx_hash: String::new(),
            index: 0,
            block_height: 1,
            tx_index: 0,
            time: 1,
            from: who(from),
            to: who(to),
            amount: Amount::new(raw, asset.decimals),
            asset: asset.clone(),
            kind: TransferKind::Token,
        }
    }

    #[test]
    fn where_it_is_looked_for() {
        use Chain::{Arbitrum, Base, Ethereum};
        assert_eq!(relay_window(Ethereum, Base, 1_000), (990, 1_036));
        assert_eq!(relay_window(Ethereum, Ethereum, 1_000), (1_000, 1_036));
        assert_eq!(relay_window(Base, Ethereum, 1_000), (998, 1_036));
        assert_eq!(relay_window(Base, Arbitrum, 1_000), (998, 1_006));
        assert_eq!(relay_window(Base, Base, 1_000), (1_000, 1_006));
    }

    #[test]
    fn a_plain_payout_and_one_through_a_swap() {
        let (coin, usdc, other) = (Asset::native(Chain::Base), token(0xc0), token(0xc1));
        let got = |t: &[Transfer], payer: u8| relay_payee(t, &who(1), &who(payer));
        // The wallet pays somebody else than the payer.
        let plain = [pays(1, 9, &usdc, 5)];
        assert_eq!(got(&plain, 7), Some((who(9), usdc.clone(), 5)));
        // Through a router (2) and a pool (3); the pool gives one coin for the other.
        let mut swap = vec![
            pays(1, 2, &coin, 100),
            pays(2, 3, &coin, 100),
            pays(3, 2, &usdc, 50),
            pays(2, 9, &usdc, 50),
        ];
        assert_eq!(got(&swap, 7), Some((who(9), usdc.clone(), 50)));
        // Somebody got a fee: the payer is still known, a stranger is not.
        swap.push(pays(3, 4, &coin, 1));
        assert_eq!(got(&swap, 9), Some((who(9), usdc.clone(), 50)));
        assert_eq!(got(&swap, 7), None);
        // Some of the chain's coin for its fees beside the token; two tokens name none.
        let fees = [pays(1, 9, &usdc, 5), pays(1, 9, &coin, 1)];
        assert_eq!(got(&fees, 7), Some((who(9), usdc.clone(), 5)));
        let two = [pays(1, 9, &usdc, 5), pays(1, 9, &other, 1)];
        assert_eq!(got(&two, 9), None);
        assert_eq!(got(&[], 9), None);
    }
}
