//! How a swap's money is shared out where one side of it has several assets (TRACING.md §4.5
//! rule 16a, ADR-0152). Before, each transfer counted the same: a speck of a second token took
//! half of the money, and with it half of the answer.

use ct_core::{Asset, Chain, Transfer};

use super::allocate::{apportion, mul_div};

/// An asset of which less than one part in this many of a whole unit moved is a speck: worth
/// under a dollar unless one unit is worth over a million dollars.
pub const SWAP_DUST_PER_WHOLE: u128 = 1_000_000;

/// Assets whose worth can be compared without a price.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// The chain's coin, itself or wrapped.
    Coin,
    /// A token made to be worth one dollar, by its contract.
    Dollar,
    /// Any other token, comparable only with itself.
    Other(Option<ct_core::Address>),
}

/// The wrapped form of the chain's coin.
fn wrapped_coin(chain: Chain) -> Option<&'static str> {
    match chain {
        Chain::Ethereum => Some("0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2"),
        Chain::Arbitrum => Some("0x82af49447d8a07e3bd95bd0d56f35241523fbab1"),
        Chain::Optimism | Chain::Base => Some("0x4200000000000000000000000000000000000006"),
        Chain::Tron => Some("TNUC9Qb1rRpS5CbWLmNMxXBjyFoydXjWFR"),
        Chain::Bitcoin => None,
    }
}

/// Dollar tokens by contract, never by symbol: anyone can call a token USDT.
fn dollar_tokens(chain: Chain) -> &'static [&'static str] {
    match chain {
        // USDT, USDC, DAI.
        Chain::Ethereum => &[
            "0xdac17f958d2ee523a2206206994597c13d831ec7",
            "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
            "0x6b175474e89094c44da98b954eedeac495271d0f",
        ],
        // USDT, USDC, bridged USDC, DAI.
        Chain::Arbitrum => &[
            "0xfd086bc7cd5c481dcc9c85ebe478a1c0b69fcbb9",
            "0xaf88d065e77c8cc2239327c5edb3a432268e5831",
            "0xff970a61a04b1ca14834a43f5de4533ebddb5cc8",
            "0xda10009cbd5d07dd0cecc66161fc93d7c9000da1",
        ],
        Chain::Optimism => &[
            "0x94b008aa00579c1307b0ef2c499ad98a8ce58e58",
            "0x0b2c639c533813f4aa9d7837caf62653d097ff85",
            "0x7f5c764cbc14f9669b88837ca1490cca17c31607",
            "0xda10009cbd5d07dd0cecc66161fc93d7c9000da1",
        ],
        // USDC, bridged USDC, DAI.
        Chain::Base => &[
            "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913",
            "0xd9aaec86b65d86f6a7b5b1b0c42ffa531710b6ca",
            "0x50c5725949a6f0c72e6c4a641f24049a917db0cb",
        ],
        // USDT.
        Chain::Tron => &["TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"],
        Chain::Bitcoin => &[],
    }
}

fn kind(a: &Asset) -> Kind {
    let Some(contract) = &a.contract else {
        return Kind::Coin;
    };
    // An Ethereum-form address is kept in lower case, a Tron one as written.
    let c = contract.as_str();
    if wrapped_coin(a.chain) == Some(c) {
        Kind::Coin
    } else if dollar_tokens(a.chain).contains(&c) {
        Kind::Dollar
    } else {
        Kind::Other(Some(contract.clone()))
    }
}

/// An amount in units that compare within its kind: 18 decimals for coins and dollars, base
/// units for any other token. Stops at the largest number (§5.1).
fn worth(kind: &Kind, a: &Asset, amount: u128) -> u128 {
    match kind {
        Kind::Other(_) => amount,
        _ => amount.saturating_mul(10u128.saturating_pow(18u32.saturating_sub(a.decimals.into()))),
    }
}

fn whole(kind: &Kind, a: &Asset) -> u128 {
    10u128.saturating_pow(match kind {
        Kind::Other(_) => a.decimals.into(),
        _ => 18,
    })
}

/// One transfer's part of a swap's money.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Part {
    pub equiv: u128,
    /// The part stands for an equal share between this many kinds of asset, whose worth beside
    /// each other is not known.
    pub equal: Option<u32>,
}

/// Shares `equiv` out over the transfers of a swap's one side. `other`: the other side's one
/// asset and amount, where it has only one. `None` for a transfer that is left out: a speck, or
/// one beside assets whose worth is all of what the other side gave.
pub(super) fn split_swap(
    equiv: u128,
    parts: &[Transfer],
    other: Option<(&Asset, u128)>,
) -> Vec<Option<Part>> {
    // The kinds, in the order they first appear, with the worth of all their transfers.
    let mut kinds: Vec<(Kind, u128, u128)> = Vec::new();
    let mut of: Vec<(usize, u128)> = Vec::new();
    for t in parts {
        let k = kind(&t.asset);
        let w = worth(&k, &t.asset, t.amount.raw);
        let i = kinds.iter().position(|x| x.0 == k).unwrap_or_else(|| {
            let unit = whole(&k, &t.asset);
            kinds.push((k, 0, unit));
            kinds.len() - 1
        });
        kinds[i].1 = kinds[i].1.saturating_add(w);
        of.push((i, w));
    }
    let speck = |x: &(Kind, u128, u128)| x.1.saturating_mul(SWAP_DUST_PER_WHOLE) < x.2;
    let all_specks = kinds.iter().all(speck);
    let mut kept: Vec<usize> = (0..kinds.len())
        .filter(|i| all_specks || !speck(&kinds[*i]))
        .collect();
    let mut given: Vec<Option<Part>> = vec![None; kinds.len()];
    let mut rest = equiv;
    // The part of the other side's worth that came back in the same kind of asset is known.
    if kept.len() > 1
        && let Some((asset, amount)) = other
        && let o = kind(asset)
        && !matches!(o, Kind::Other(_))
        && let total = worth(&o, asset, amount)
        && total > 0
        && let Some(at) = kept.iter().position(|i| kinds[*i].0 == o)
    {
        let i = kept.remove(at);
        let all = kinds[i].1 >= total;
        let share = if all {
            equiv
        } else {
            mul_div(equiv, kinds[i].1, total)
        };
        given[i] = Some(Part {
            equiv: share,
            equal: None,
        });
        rest -= share;
        if all {
            kept.clear();
        }
    }
    let equal = (kept.len() > 1).then_some(kept.len() as u32);
    for (i, share) in kept.iter().zip(apportion(rest, &vec![1; kept.len()])) {
        given[*i] = Some(Part {
            equiv: share,
            equal,
        });
    }
    // Within a kind, by worth.
    let mut out = vec![None; parts.len()];
    for (k, part) in given.iter().enumerate() {
        let Some(part) = part else { continue };
        let at: Vec<usize> = (0..parts.len()).filter(|p| of[*p].0 == k).collect();
        let weights: Vec<u128> = at.iter().map(|p| of[*p].1).collect();
        for (p, share) in at.iter().zip(apportion(part.equiv, &weights)) {
            out[*p] = Some(Part {
                equiv: share,
                equal: part.equal,
            });
        }
    }
    out
}

/// What a flow's note adds where its share is an equal one.
pub(super) fn equal_note(equal: Option<u32>) -> String {
    equal.map_or(String::new(), |n| {
        format!("; shared equally between {n} assets, whose worth beside each other is not known")
    })
}

#[cfg(test)]
mod tests {
    use ct_core::{Address, Amount, TransferKind};

    use super::*;

    const USDT: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";
    const DAI: &str = "0x6b175474e89094c44da98b954eedeac495271d0f";
    const WETH: &str = "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2";
    const E18: u128 = 1_000_000_000_000_000_000;

    fn at(contract: &str) -> Address {
        Address::parse(Chain::Ethereum, contract).unwrap()
    }
    fn token(contract: &str, decimals: u8) -> Asset {
        Asset::token(Chain::Ethereum, at(contract), "T", decimals)
    }
    fn other(n: u8) -> Asset {
        token(&format!("0x{n:040x}"), 18)
    }
    fn eth() -> Asset {
        Asset::native(Chain::Ethereum)
    }
    fn moved(asset: &Asset, amount: u128) -> Transfer {
        Transfer {
            asset: asset.clone(),
            amount: Amount::new(amount, asset.decimals),
            tx_hash: String::new(),
            index: 0,
            block_height: 1,
            tx_index: 0,
            time: 0,
            from: at(WETH),
            to: at(DAI),
            kind: TransferKind::Token,
        }
    }
    fn shares(parts: &[(Asset, u128)], other: Option<(&Asset, u128)>) -> Vec<Option<u128>> {
        let parts: Vec<_> = parts.iter().map(|(a, n)| moved(a, *n)).collect();
        split_swap(1_000, &parts, other)
            .into_iter()
            .map(|p| p.map(|p| p.equiv))
            .collect()
    }

    #[test]
    fn a_speck_gets_nothing() {
        // One base unit of a second token took half of the money (review 19).
        assert_eq!(
            shares(&[(eth(), E18), (other(9), 1)], None),
            [Some(1_000), None]
        );
        // The line itself: a millionth of a whole one is no speck, one base unit less is.
        let line = E18 / SWAP_DUST_PER_WHOLE;
        assert_eq!(
            shares(&[(eth(), E18), (other(9), line)], None),
            [Some(500), Some(500)]
        );
        assert_eq!(
            shares(&[(eth(), E18), (other(9), line - 1)], None),
            [Some(1_000), None]
        );
        // Specks only: they are all there is.
        assert_eq!(
            shares(&[(eth(), 1), (other(9), 1)], None),
            [Some(500), Some(500)]
        );
        // Specks of one asset in several transfers are judged together.
        assert_eq!(
            shares(
                &[(eth(), line / 2), (other(9), E18), (eth(), line / 2)],
                None
            ),
            [Some(250), Some(500), Some(250)]
        );
    }

    #[test]
    fn assets_of_one_worth_are_shared_by_it() {
        let (usdt, dai, weth) = (token(USDT, 6), token(DAI, 18), token(WETH, 18));
        assert_eq!(
            shares(&[(usdt.clone(), 75_000_000), (dai, 25 * E18)], None),
            [Some(750), Some(250)]
        );
        assert_eq!(
            shares(&[(eth(), 9 * E18), (weth, E18)], None),
            [Some(900), Some(100)]
        );
        // Two transfers of one token, by what each moved.
        assert_eq!(
            shares(&[(other(9), E18), (other(9), 3 * E18)], None),
            [Some(250), Some(750)]
        );
        // A token that only calls itself USDT is not one.
        assert_eq!(
            shares(&[(usdt, 75_000_000), (other(8), 25 * E18)], None),
            [Some(500), Some(500)]
        );
    }

    #[test]
    fn what_came_back_in_the_same_kind_is_known() {
        let (usdt, dai) = (token(USDT, 6), token(DAI, 18));
        let paid = Some((&usdt, 100_000_000));
        // 100 dollars given: 40 came back as another dollar, so the ether stands for 60.
        assert_eq!(
            shares(&[(dai.clone(), 40 * E18), (eth(), 1)], paid),
            [Some(1_000), None]
        );
        assert_eq!(
            shares(&[(dai.clone(), 40 * E18), (eth(), E18)], paid),
            [Some(400), Some(600)]
        );
        // All of it came back: what else came is worth nothing here.
        assert_eq!(
            shares(&[(dai.clone(), 100 * E18), (eth(), E18)], paid),
            [Some(1_000), None]
        );
        assert_eq!(
            shares(&[(other(8), E18), (dai, 40 * E18), (eth(), E18)], paid),
            [Some(300), Some(400), Some(300)]
        );
    }

    #[test]
    fn an_equal_share_says_so() {
        let parts = [moved(&eth(), E18), moved(&other(9), E18)];
        let got = split_swap(1_001, &parts, Some((&other(7), E18)));
        assert_eq!(
            got,
            [
                Some(Part {
                    equiv: 501,
                    equal: Some(2)
                }),
                Some(Part {
                    equiv: 500,
                    equal: Some(2)
                })
            ]
        );
        assert!(equal_note(Some(2)).contains("shared equally between 2 assets"));
        assert_eq!(equal_note(None), "");
        assert_eq!(
            split_swap(7, &parts[..1], None),
            [Some(Part {
                equiv: 7,
                equal: None
            })]
        );
    }
}
