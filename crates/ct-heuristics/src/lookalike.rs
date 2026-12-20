//! Look-alike addresses among one wallet's counterparties (`docs/TRACING.md` §4.6, ADR-0059).
//!
//! Address poisoning: someone makes an address that begins and ends like one a wallet deals
//! with, and gets it into the wallet's history (a tiny payment, a worthless token), hoping the
//! owner later copies the wrong one. That two addresses share their first and last characters
//! is a fact anyone can check by reading them; that one was made to be mistaken for the other
//! is an inference, and never more than Low.

use std::collections::BTreeMap;

use ct_core::{Address, Asset, Chain, Confidence, Transfer};

/// Characters two addresses must share at the end (after nothing is cut there) to count as
/// look-alikes: the end is what copies match first.
pub const LOOKALIKE_MIN_END: usize = 4;
/// Characters an Ethereum or rollup pair must share in all, start (after `0x`) and end
/// together: hex digits are cheap to match, and four alone agree by chance too often.
pub const LOOKALIKE_MIN_SHARED_EVM: usize = 7;
/// The same for Tron (after the `T`): its addresses are costly to make to order, and the
/// copies seen match the end and little else (TRACING.md §4.6 has the page this was set on).
pub const LOOKALIKE_MIN_SHARED_TRON: usize = 4;
/// The heuristic's id in claims.
pub const LOOKALIKE_HEURISTIC: &str = "address.lookalike";
/// The reading is never stronger than this: the characters match, why they match is not known.
pub const LOOKALIKE_CONFIDENCE: Confidence = Confidence::Low;

/// The part of an account address that differs from address to address, as it is compared:
/// an Ethereum or rollup address's 40 hex digits without their case (the case is only a
/// checksum), a Tron address after its `T`. `None` for Bitcoin.
fn body(a: &Address) -> Option<String> {
    match a.chain() {
        Chain::Bitcoin => None,
        Chain::Tron => a.as_str().strip_prefix('T').map(str::to_string),
        _ => Some(a.as_str().trim_start_matches("0x").to_ascii_lowercase()),
    }
}

/// How many characters two different addresses of one form share at the start and at the end
/// (after `0x` or `T`). `None` for the same address, for addresses of different forms and for
/// Bitcoin.
pub fn shared_ends(a: &Address, b: &Address) -> Option<(usize, usize)> {
    if a.chain().is_evm() != b.chain().is_evm() {
        return None;
    }
    let (x, y) = (body(a)?, body(b)?);
    if x == y || x.len() != y.len() {
        return None;
    }
    let start = x.bytes().zip(y.bytes()).take_while(|(p, q)| p == q).count();
    let end = x
        .bytes()
        .rev()
        .zip(y.bytes().rev())
        .take_while(|(p, q)| p == q)
        .count();
    Some((start, end))
}

/// The shared characters a pair of this chain needs in all.
pub fn min_shared(chain: Chain) -> usize {
    if chain == Chain::Tron {
        LOOKALIKE_MIN_SHARED_TRON
    } else {
        LOOKALIKE_MIN_SHARED_EVM
    }
}

/// Whether two addresses are look-alikes: at least [`LOOKALIKE_MIN_END`] shared characters
/// at the end, and with the shared start at least the chain's [`min_shared`].
pub fn look_alike(a: &Address, b: &Address) -> Option<(usize, usize)> {
    shared_ends(a, b).filter(|(s, e)| *e >= LOOKALIKE_MIN_END && s + e >= min_shared(a.chain()))
}

/// A movement between the wallet and one of its counterparties, as read from the chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub tx_hash: String,
    pub block_height: u64,
    /// Unix seconds.
    pub time: u64,
    /// `true`: the counterparty paid the wallet; `false`: the wallet's history shows a
    /// transfer from the wallet to it (a token contract can write such a transfer without
    /// the wallet's signature).
    pub incoming: bool,
    pub asset: Asset,
    pub amount: u128,
}

/// Two look-alike addresses in one wallet's movements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookAlike {
    /// The address that appears later in the movements read.
    pub later: Address,
    /// The address it looks like: the wallet itself, or the look-alike counterparty that
    /// appears first.
    pub earlier: Address,
    /// Shared characters after `0x` or `T`.
    pub shared_start: usize,
    pub shared_end: usize,
    /// The first movement with `later` among those read.
    pub later_first: Seen,
    /// The first movement with `earlier`; `None` when `earlier` is the wallet itself.
    pub earlier_first: Option<Seen>,
    /// Transfers from the wallet to `later` among the movements read, and the first of them.
    pub paid_later: usize,
    pub first_paid_later: Option<Seen>,
}

/// Look-alike pairs among the counterparties in `transfers`, movements of `wallet` in any
/// order and of any asset (transfers that do not touch the wallet, and its payments to
/// itself, are skipped). Each later-appearing address is reported once, against the wallet
/// itself if it looks like it, else against the earliest-appearing address it looks like.
/// Ordered by the later address's first appearance.
///
/// Only the movements given are compared: "earlier" and "later" are their order here, not
/// necessarily in the wallet's whole history.
pub fn lookalikes(wallet: &Address, transfers: &[Transfer]) -> Vec<LookAlike> {
    struct Party<'a> {
        address: &'a Address,
        first: &'a Transfer,
        paid: usize,
        first_paid: Option<&'a Transfer>,
    }
    let mut order: Vec<&Transfer> = transfers
        .iter()
        .filter(|t| (&t.from == wallet) != (&t.to == wallet))
        .collect();
    order.sort_by_key(|t| (t.block_height, t.tx_index, t.index));
    let mut parties: Vec<Party<'_>> = Vec::new();
    let mut index: BTreeMap<&str, usize> = BTreeMap::new();
    for t in order {
        let outgoing = &t.from == wallet;
        let other = if outgoing { &t.to } else { &t.from };
        let i = *index.entry(other.as_str()).or_insert_with(|| {
            parties.push(Party {
                address: other,
                first: t,
                paid: 0,
                first_paid: None,
            });
            parties.len() - 1
        });
        if outgoing {
            parties[i].paid += 1;
            parties[i].first_paid.get_or_insert(t);
        }
    }
    let seen = |t: &Transfer| Seen {
        tx_hash: t.tx_hash.clone(),
        block_height: t.block_height,
        time: t.time,
        incoming: &t.to == wallet,
        asset: t.asset.clone(),
        amount: t.amount.raw,
    };
    let mut found = Vec::new();
    for (i, p) in parties.iter().enumerate() {
        let (earlier, earlier_first, (shared_start, shared_end)) =
            if let Some(shared) = look_alike(wallet, p.address) {
                (wallet, None, shared)
            } else if let Some((e, shared)) = parties[..i]
                .iter()
                .find_map(|e| look_alike(e.address, p.address).map(|s| (e, s)))
            {
                (e.address, Some(seen(e.first)), shared)
            } else {
                continue;
            };
        found.push(LookAlike {
            later: p.address.clone(),
            earlier: earlier.clone(),
            shared_start,
            shared_end,
            later_first: seen(p.first),
            earlier_first,
            paid_later: p.paid,
            first_paid_later: p.first_paid.map(seen),
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use ct_core::{Amount, TransferKind};

    use super::*;

    fn eth(s: &str) -> Address {
        Address::parse(Chain::Ethereum, s).unwrap()
    }

    const WALLET: &str = "0x1111111111111111111111111111111111111111";
    const REAL: &str = "0xabc4567890123456789012345678901234def012";
    // Same first 4 and last 6 as REAL.
    const COPY: &str = "0xabc4000000000000000000000000000000def012";
    const OTHER: &str = "0x3333333333333333333333333333333333333333";

    fn transfer(block: u64, from: &str, to: &str, amount: u128) -> Transfer {
        Transfer {
            tx_hash: format!("0x{block:064x}"),
            index: 0,
            block_height: block,
            tx_index: 0,
            time: 1_700_000_000 + block * 12,
            from: eth(from),
            to: eth(to),
            asset: Asset::native(Chain::Ethereum),
            amount: Amount::new(amount, 18),
            kind: TransferKind::Native,
        }
    }

    #[test]
    fn shared_characters_are_counted_after_the_prefix_without_case() {
        assert_eq!(shared_ends(&eth(REAL), &eth(COPY)), Some((4, 6)));
        assert_eq!(look_alike(&eth(REAL), &eth(COPY)), Some((4, 6)));
        // The same address in another case is the same address.
        assert_eq!(
            shared_ends(
                &eth(REAL),
                &eth(&REAL.to_ascii_uppercase().replace("0X", "0x"))
            ),
            None
        );
        assert_eq!(shared_ends(&eth(REAL), &eth(OTHER)), Some((0, 0)));
        assert_eq!(look_alike(&eth(REAL), &eth(OTHER)), None);

        // The end alone is not enough on Ethereum; three at the end never are.
        let end_only = "0x00c4567890123456789012345678901234def012";
        assert_eq!(shared_ends(&eth(REAL), &eth(end_only)), Some((0, 38)));
        assert!(look_alike(&eth(REAL), &eth(end_only)).is_some());
        let four = "0x0000000000000000000000000000000000dff012";
        assert_eq!(shared_ends(&eth(REAL), &eth(four)), Some((0, 4)));
        assert_eq!(look_alike(&eth(REAL), &eth(four)), None);
        let three_four = "0xabc0000000000000000000000000000000dff012";
        assert_eq!(look_alike(&eth(REAL), &eth(three_four)), Some((3, 4)));
        let end_short = "0xabc4567890123456789012345678901234de0012";
        assert_eq!(shared_ends(&eth(REAL), &eth(end_short)), Some((36, 3)));
        assert_eq!(look_alike(&eth(REAL), &eth(end_short)), None);
    }

    #[test]
    fn tron_addresses_compare_after_the_t_and_keep_their_case() {
        let a = Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap();
        let b = Address::parse(Chain::Tron, "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7").unwrap();
        assert_eq!(shared_ends(&a, &b), Some((0, 0)));
        assert_eq!(shared_ends(&a, &a), None);
        // Another form is never compared.
        assert_eq!(shared_ends(&a, &eth(REAL)), None);
        let btc = Address::parse(Chain::Bitcoin, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").unwrap();
        assert_eq!(shared_ends(&btc, &btc), None);
        // Two Bitcoin addresses of one length are not compared either (the rule is for
        // account addresses; these two share their first character).
        let other = Address::parse(Chain::Bitcoin, "12cbQLTFMXRnSzktFkuoG3eHoMeFtpTu3S").unwrap();
        assert_eq!(btc.as_str().len(), other.as_str().len());
        assert_eq!(shared_ends(&btc, &other), None);
        assert_eq!(look_alike(&btc, &other), None);
    }

    /// A real page: the address a 2025 seizure affidavit calls Target Property 36 (the UI's
    /// recorded `tron_address_tp36.json`). It made two USDT payments; within minutes eleven
    /// addresses sent it a few sun or a worthless token. Three of them end like one of the two
    /// payees in at least four characters and are named (the two that sent a worthless "USDT"
    /// of the payment's own digits share six and the first one too); six share only the last
    /// three and two fewer, and are not named: three characters agree by chance too often.
    #[test]
    fn the_copies_on_a_real_tron_page() {
        let t = |s: &str| Address::parse(Chain::Tron, s).unwrap();
        let wallet = t("TL192dbA29m2pyaug7m7gHCurzGbzFnLEx");
        let rows: &[(u64, bool, &str)] = &[
            (71336552, true, "TAZEkqkjuHkYznF3Q8g9PKbpRuUNtUbgCB"),
            (71336565, true, "TNVohHyJu4R6XUaRcstttCkxxQCG7rzgCB"),
            (71336581, false, "TBqMnLpeUFNMtHvxRXfWnmejTUHGVjtQia"),
            (71336582, true, "TZ8nYYgTKGL8Eg9aLh17TayEmcmWpe1Qia"),
            (71336585, true, "TTmo1w8Z4SRYVdZGFr9tLiF4dwz3CZDQia"),
            (71336734, true, "TBrfVpVuovP4GxKMES2pjYZNdfbAVjtQia"),
            (71336960, false, "TKmyTRdBaKXviN5MCJHD7nvfmoSTQ6zzmS"),
            (71336961, true, "TRPWxvKmzGW7HECzdSfCUjRtFbpPGNzzmS"),
            (71336963, true, "TQPSUKyQ13gG8GvXBeNJtNiUfDckCUqzmS"),
            (71336965, true, "TEGP8LzcpCZ1gk6cLJsmuCLjxR2MVoozmS"),
            (71336968, true, "TS7r8EDafchD6dqCFtvJzWuCxWCZhwbzmS"),
            (71336975, true, "TKCDkczZsboJry5fSxtBKELxozriQ6zzmS"),
            (71413632, true, "TMMF2wEzg3ywHSWrAezttfdWpuBt1Az5TV"),
            (71413650, false, "TPwezUWpEGmFBENNWJHwXHRG1D2NCEEt5s"),
            (71413763, true, "TNPm59uGKFwAUrb18HRbkrP3DSnu8f6CG7"),
            (71413766, true, "TZ8CzwyNxDuKLm7wPtA6oevCP1KQfskDTV"),
        ];
        let moves: Vec<Transfer> = rows
            .iter()
            .map(|(block, incoming, other)| {
                let (from, to) = if *incoming {
                    (t(other), wallet.clone())
                } else {
                    (wallet.clone(), t(other))
                };
                Transfer {
                    tx_hash: format!("{block:064x}"),
                    index: 0,
                    block_height: *block,
                    tx_index: 0,
                    time: 0,
                    from,
                    to,
                    asset: Asset::native(Chain::Tron),
                    amount: Amount::new(1, 6),
                    kind: TransferKind::Native,
                }
            })
            .collect();
        let found = lookalikes(&wallet, &moves);
        let named: Vec<(&str, &str, usize, usize)> = found
            .iter()
            .map(|f| {
                (
                    &f.later.as_str()[..6],
                    &f.earlier.as_str()[..6],
                    f.shared_start,
                    f.shared_end,
                )
            })
            .collect();
        assert_eq!(
            named,
            [
                ("TBrfVp", "TBqMnL", 1, 6),
                ("TRPWxv", "TKmyTR", 0, 4),
                ("TKCDkc", "TKmyTR", 1, 6),
            ]
        );
        // Every one named came to the wallet after it paid the address it looks like, and the
        // wallet paid none of them.
        assert!(found.iter().all(|f| f.later_first.incoming
            && f.earlier_first.as_ref().is_some_and(|e| !e.incoming)
            && f.paid_later == 0));
    }

    #[test]
    fn the_later_address_is_reported_against_the_earlier_one() {
        let w = eth(WALLET);
        let moves = [
            // Given newest first, as an activity page is.
            transfer(40, WALLET, COPY, 5_000),
            transfer(30, COPY, WALLET, 1),
            transfer(20, OTHER, WALLET, 9),
            transfer(10, WALLET, REAL, 5_000),
        ];
        let found = lookalikes(&w, &moves);
        assert_eq!(found.len(), 1);
        let f = &found[0];
        assert_eq!((f.later.as_str(), f.earlier.as_str()), (COPY, REAL));
        assert_eq!((f.shared_start, f.shared_end), (4, 6));
        assert!(f.later_first.incoming);
        assert_eq!(f.later_first.block_height, 30);
        let earlier = f.earlier_first.as_ref().unwrap();
        assert!(!earlier.incoming);
        assert_eq!(earlier.block_height, 10);
        assert_eq!(f.paid_later, 1);
        assert_eq!(f.first_paid_later.as_ref().unwrap().block_height, 40);
    }

    #[test]
    fn order_is_the_order_read_and_nothing_else_is_reported() {
        let w = eth(WALLET);
        // Only the later part of the history: the copy now comes first, and is the "earlier".
        let moves = [
            transfer(30, COPY, WALLET, 1),
            transfer(50, WALLET, REAL, 5_000),
        ];
        let found = lookalikes(&w, &moves);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].later.as_str(), found[0].earlier.as_str()),
            (REAL, COPY)
        );
        assert_eq!(found[0].paid_later, 1);
        // No look-alikes, a payment to itself, a transfer between others: nothing.
        let none = [
            transfer(1, WALLET, WALLET, 1),
            transfer(2, OTHER, REAL, 1),
            transfer(3, WALLET, OTHER, 1),
            transfer(4, REAL, WALLET, 1),
        ];
        assert!(lookalikes(&w, &none).is_empty());
    }

    #[test]
    fn a_copy_of_the_wallet_itself_and_several_copies_of_one_address() {
        let w = eth(WALLET);
        let own_copy = "0x1111000000000000000000000000000000001111";
        let copy2 = "0xabc4ffffffffffffffffffffffffffffffdef012";
        let moves = [
            transfer(10, WALLET, REAL, 5_000),
            transfer(20, own_copy, WALLET, 1),
            transfer(30, COPY, WALLET, 1),
            transfer(40, copy2, WALLET, 1),
        ];
        let found = lookalikes(&w, &moves);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].later.as_str(), own_copy);
        assert_eq!(found[0].earlier, w);
        assert!(found[0].earlier_first.is_none());
        // Both copies are reported against the address that appeared first.
        assert_eq!(found[1].earlier.as_str(), REAL);
        assert_eq!(found[2].earlier.as_str(), REAL);
        assert_eq!(found[2].later.as_str(), copy2);
        assert_eq!(found[2].paid_later, 0);
    }
}
