//! The movements follow real accounts inside the service, read from the ledger on 24 December
//! 2026: the same steps, coins and accounts (transactions shortened to their first six
//! characters, some long amounts rounded). Where a case was not seen on the ledger, the test
//! says so. The reader's own tests read the ledger's answers as they were saved.

use super::*;
use crate::Address;

const USDT: &str = "nep141:eth-0xdac17f958d2ee523a2206206994597c13d831ec7.omft.near";
const TRON_USDT_TOKEN: &str = "nep141:tron-d28a265909efecdcee7c5028585214ea0b96f015.omft.near";
const POL_USDC: &str = "nep141:pol-0x3c499c542cef5e3811e1192ce70d8cc03d5c3359.omdep.near";
const ETH: &str = "nep141:eth.omft.near";
const NEAR: &str = "nep141:wrap.near";
const HOT_BNB: &str = "nep245:v2_1.omni.hot.tg:56_11111111111111111111";

/// One movement: transaction, coin, signed amount, what was held before, the other account.
fn mv(tx: &str, token: &str, amount: i128, before: u128, other: Option<&str>) -> IntentsMove {
    IntentsMove {
        tx: tx.into(),
        at: 0,
        token: token.into(),
        amount: amount.unsigned_abs(),
        incoming: amount > 0,
        other: other.map(Into::into),
        held_before: before,
        decimals: None,
    }
}

fn credit(tx: &str, token: &str, amount: u128) -> IntentsCredit {
    IntentsCredit {
        tx: tx.into(),
        at: 0,
        account: "a".into(),
        token: token.into(),
        amount,
    }
}

fn followed(left: &[usize], inside: &[usize], pending: bool) -> IntentsRun {
    IntentsRun::Followed {
        left: left.to_vec(),
        inside: inside.to_vec(),
        pending,
    }
}

const S: Option<&str> = Some(INTENTS_SETTLEMENT);

/// 720.183388 USDT paid in on Ethereum, 719.348028 USDT withdrawn to Tron.
fn plain() -> (IntentsCredit, Vec<IntentsMove>) {
    (
        credit("HrcHv8", USDT, 720_183_388),
        vec![
            mv("HrcHv8", USDT, 720_183_388, 0, None),
            mv("Hogo69", USDT, -720_183_388, 720_183_388, S),
            mv("2bsL6x", TRON_USDT_TOKEN, 719_348_028, 0, S),
            mv("3hRtRj", TRON_USDT_TOKEN, -719_348_028, 719_348_028, None),
        ],
    )
}

#[test]
fn a_swap_settled_through_the_service_is_followed_to_its_withdrawal() {
    let (c, moves) = plain();
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[3], &[], false)
    );
    // Nothing of the payment is left: later movements need not be read.
    assert_eq!(follow_intents(&c, &moves, true), followed(&[3], &[], false));
}

#[test]
fn a_swap_not_settled_yet_is_said_as_pending() {
    let (c, moves) = plain();
    for n in 1..=3 {
        let run = follow_intents(&c, &moves[..n], false);
        assert_eq!(run, followed(&[], &[], true), "{n} movements");
        // Unless later movements are there to read.
        assert_eq!(follow_intents(&c, &moves[..n], true), IntentsRun::ReadOn);
    }
    assert_eq!(follow_intents(&c, &[], false), IntentsRun::NotThere);
}

#[test]
fn a_bridge_fee_bought_on_the_way_and_an_apps_fee_are_not_payouts_to_someone_else() {
    // Paid out on Polygon through the second bridge, whose fee is paid in NEAR: a little of
    // the coin is exchanged for it in the withdrawal's own transaction.
    let c = credit("HjXaYZ", USDT, 28_278_941);
    let moves = [
        mv("HjXaYZ", USDT, 28_278_941, 0, None),
        mv("5MD6jk", USDT, -28_278_941, 28_278_941, S),
        mv("AFzhse", POL_USDC, 28_241_565, 0, S),
        mv("GspLpQ", POL_USDC, -10_050, 28_241_565, Some("609214")),
        mv("GspLpQ", NEAR, 4_524_886_878, 0, Some("824ffe")),
        mv("GspLpQ", NEAR, -4_524_886_878, 0, None),
        mv("GspLpQ", POL_USDC, -28_231_515, 28_241_565, None),
    ];
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[5, 6], &[], false)
    );
    // An app's fee, to an account that gives nothing back.
    let c = credit("5zFnB5", USDT, 41_136_157);
    let moves = [
        mv("5zFnB5", USDT, 41_136_157, 0, None),
        mv("899iPZ", USDT, -41_136_157, 41_136_157, S),
        mv("4ExftT", TRON_USDT_TOKEN, 41_088_745, 0, S),
        mv("GhsAh8", TRON_USDT_TOKEN, -487, 41_088_745, Some("5880ad")),
        mv("GhsAh8", TRON_USDT_TOKEN, -41_088_258, 41_088_745, None),
    ];
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[4], &[], false)
    );
}

#[test]
fn the_older_form_swaps_and_withdraws_in_one_transaction() {
    // October 2025: the coin wanted is listed before the ones given for it.
    let c = credit("4VXwTb", ETH, 13_283_217_609_873_194);
    let moves = [
        mv("4VXwTb", ETH, 13_283_217_609_873_194, 0, None),
        mv(
            "14aohv",
            HOT_BNB,
            45_235_262_100_000_000,
            0,
            Some("solver-priv"),
        ),
        mv(
            "14aohv",
            ETH,
            -13_283_217_610,
            13_283_217_609_873_194,
            Some("7066"),
        ),
        mv(
            "14aohv",
            ETH,
            -13_283_204_326_655_584,
            13_283_217_609_873_194,
            Some("solver-priv"),
        ),
        mv("14aohv", HOT_BNB, -45_235_262_100_000_000, 0, None),
    ];
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[4], &[], false)
    );
}

#[test]
fn a_payment_given_back_leaves_in_the_coin_it_came_in() {
    let c = credit("CfWiS5", USDT, 9_000_000);
    let moves = [
        mv("CfWiS5", USDT, 9_000_000, 0, None),
        mv("FvwHSk", USDT, -9_000_000, 9_000_000, S),
        mv("UugVWi", USDT, 9_000_000, 0, S),
        mv("UugVWi", USDT, -9_000_000, 0, None),
    ];
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[3], &[], false)
    );
}

#[test]
fn money_moved_to_another_account_is_said_and_not_followed() {
    // One deposit address of an app that gathers its customers' payments in one account:
    // each payment is moved on whole, and nothing ever comes back.
    let hub = Some("d0b3a1f97d");
    let moves = [
        mv("234hcJ", USDT, 24_399_980, 0, None),
        mv("9erNWt", USDT, -24_399_980, 24_399_980, hub),
        mv("DSqKez", USDT, 23_999_980, 0, None),
        mv("8UQqSN", USDT, -23_999_980, 23_999_980, hub),
    ];
    let first = credit("234hcJ", USDT, 24_399_980);
    assert_eq!(
        follow_intents(&first, &moves[..2], false),
        followed(&[], &[1], false)
    );
    let second = credit("DSqKez", USDT, 23_999_980);
    assert_eq!(
        follow_intents(&second, &moves, false),
        followed(&[], &[3], false)
    );
    // The next payment comes in after the first has gone: another run.
    assert_eq!(
        follow_intents(&first, &moves, false),
        followed(&[], &[1], false)
    );
}

#[test]
fn an_account_that_holds_other_money_is_never_divided() {
    let (c, clean) = plain();
    // It held some of the coin already; it was paid again before the first payment left; it
    // held some of the coin it was given (made-up changes to the real run).
    let mut held = clean.clone();
    held[0].held_before = 5_000_000;
    let mut paid_again = clean.clone();
    paid_again.insert(1, mv("Aother", USDT, 1_000_000, 720_183_388, None));
    let mut held_other = clean.clone();
    held_other[2].held_before = 719_349;
    // It spent a coin the payment never was, or more than there was of it.
    let mut spent = clean.clone();
    spent.insert(2, mv("Bother", ETH, -5, 5, None));
    let mut more = clean.clone();
    more[3].amount += 720_000;
    // Another account paid it out of the blue.
    let mut gift = clean.clone();
    gift.insert(1, mv("Cother", ETH, 5, 0, Some("someone")));
    for (what, moves) in [
        ("held the coin before", held),
        ("paid again", paid_again),
        ("held the coin wanted", held_other),
        ("spent another coin", spent),
        ("spent more", more),
        ("a gift", gift),
    ] {
        assert_eq!(
            follow_intents(&c, &moves, false),
            IntentsRun::Mixed,
            "{what}"
        );
    }
    // Rounding left behind by an earlier payment is not other money.
    let mut dust = clean.clone();
    dust[0].held_before = 720;
    dust[2].held_before = 719;
    assert_eq!(follow_intents(&c, &dust, false), followed(&[3], &[], false));
    // What comes in after the payment has left is another payment's.
    let mut later = clean;
    later.push(mv("Dother", USDT, 1_000_000, 0, None));
    assert_eq!(
        follow_intents(&c, &later, false),
        followed(&[3], &[], false)
    );
}

#[test]
fn a_swap_paid_in_two_parts_and_one_still_open_from_before() {
    // The settlement account pays the coin wanted, and after its withdrawal a rest of the coin
    // given comes back (made up from the real run: no such case was met).
    let (c, mut moves) = plain();
    moves.push(mv("Rest11", USDT, 20_000_000, 0, S));
    assert_eq!(follow_intents(&c, &moves, false), followed(&[3], &[], true));
    moves.push(mv("Rest22", USDT, -20_000_000, 20_000_000, None));
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[3, 5], &[], false)
    );
    // Paid anew before that: the coin is not told apart any more, and the first run is over.
    let (c, mut moves) = plain();
    moves.push(mv("Nextin", ETH, 7, 0, None));
    moves.push(mv("Rest11", USDT, 20_000_000, 0, S));
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[3], &[], false)
    );
    // An earlier payment's swap was still open when this one came in.
    let (c, real) = plain();
    let before = |settled: bool| {
        let mut m = vec![
            mv("Early1", ETH, 5_000_000_000, 0, None),
            mv("Early2", ETH, -5_000_000_000, 5_000_000_000, S),
        ];
        if settled {
            m.push(mv("Early3", NEAR, 9_000_000_000, 0, S));
            m.push(mv("Early4", NEAR, -9_000_000_000, 9_000_000_000, None));
        }
        m.extend(real.clone());
        m
    };
    assert_eq!(follow_intents(&c, &before(false), false), IntentsRun::Mixed);
    assert_eq!(
        follow_intents(&c, &before(true), false),
        followed(&[7], &[], false)
    );
}

#[test]
fn a_withdrawal_that_came_back_is_not_a_payout() {
    // As the contract's `ft_resolve_withdraw` returns a coin the other contract refused
    // (made up from the real run: no such case was met).
    let (c, mut moves) = plain();
    let back = mv("3hRtRj", TRON_USDT_TOKEN, 719_348_028, 0, None);
    moves.push(back);
    assert_eq!(follow_intents(&c, &moves, false), followed(&[], &[], true));
    // Withdrawn again: that one counts.
    moves.push(mv(
        "Egain1",
        TRON_USDT_TOKEN,
        -719_348_028,
        719_348_028,
        None,
    ));
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[5], &[], false)
    );
}

#[test]
fn a_part_left_in_the_account_is_pending_and_two_withdrawals_are_two_payouts() {
    let (c, mut moves) = plain();
    moves[3].amount = 300_000_000;
    assert_eq!(follow_intents(&c, &moves, false), followed(&[3], &[], true));
    moves.push(mv(
        "Second",
        TRON_USDT_TOKEN,
        -419_348_028,
        419_348_028,
        None,
    ));
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[3, 4], &[], false)
    );
}

#[test]
fn coins_and_chains_by_the_ledgers_names() {
    let coin = |t: &str| intents_coin(t).map(|c| (c.chain, c.contract));
    assert_eq!(coin("nep141:nbtc.bridge.near"), Some(("btc".into(), None)));
    assert_eq!(coin("nep141:btc.omft.near"), Some(("btc".into(), None)));
    assert_eq!(
        coin(USDT),
        Some((
            "eth".into(),
            Some("0xdac17f958d2ee523a2206206994597c13d831ec7".into())
        ))
    );
    assert_eq!(
        coin(TRON_USDT_TOKEN),
        Some((
            "tron".into(),
            Some("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".into())
        ))
    );
    assert_eq!(coin(HOT_BNB), Some(("bnb".into(), None)));
    assert_eq!(
        coin("nep245:v2_1.omni.hot.tg:1117_"),
        Some(("ton".into(), None))
    );
    assert_eq!(
        coin("nep141:aaaaaa20d9e0e2461697782ef11675f668207961.factory.bridge.near"),
        Some((
            "eth".into(),
            Some("0xaaaaaa20d9e0e2461697782ef11675f668207961".into())
        ))
    );
    assert_eq!(
        coin("nep141:token.sweat"),
        Some(("near".into(), Some("token.sweat".into())))
    );
    assert_eq!(coin("nep245:v2_1.omni.hot.tg:999_abc"), None);
    assert_eq!(coin("nep171:some.nft"), None);

    assert_eq!(intents_symbol(USDT), Some("USDT"));
    assert_eq!(intents_symbol(POL_USDC), Some("USDC"));
    assert_eq!(intents_symbol("nep141:base.omft.near"), Some("ETH"));
    assert_eq!(intents_symbol("nep141:token.sweat"), None);
    assert_eq!(intents_chain("tron"), Some(Chain::Tron));
    assert_eq!(intents_chain("sol"), None);
    assert_eq!(intents_chain_name("btc"), "Bitcoin");
    assert_eq!(intents_chain_name("sol"), "Solana");
    assert_eq!(intents_chain_name("newchain"), "NEWCHAIN");
    // Who pays a coin out on its own chain: the service's published wallet there, for the
    // coins of its own bridge only.
    assert_eq!(
        intents_payer(USDT),
        Some((Chain::Ethereum, INTENTS_TREASURY_EVM))
    );
    assert_eq!(
        intents_payer(TRON_USDT_TOKEN),
        Some((Chain::Tron, INTENTS_TREASURY_TRON))
    );
    assert_eq!(
        intents_payer("nep141:btc.omft.near"),
        Some((Chain::Bitcoin, INTENTS_OLD_TREASURY_BTC))
    );
    for other in ["nep141:nbtc.bridge.near", POL_USDC, HOT_BNB, NEAR] {
        assert_eq!(intents_payer(other), None, "{other}");
    }
    for (chain, address) in [
        (Chain::Ethereum, INTENTS_TREASURY_EVM),
        (Chain::Tron, INTENTS_TREASURY_TRON),
        (Chain::Bitcoin, INTENTS_OLD_TREASURY_BTC),
    ] {
        assert!(Address::parse(chain, address).is_ok(), "{address}");
    }
    // The second bridge's BNB Smart Chain recipient of a real withdrawal.
    let to = hot_address("bnb", "4RdeYaBq8SLUypGdrB8cHqStngBZ").unwrap();
    assert!(Address::parse(Chain::Ethereum, &to).is_ok(), "{to}");
    assert_eq!(hot_address("ton", "4RdeYaBq8SLUypGdrB8cHqStngBZ"), None);
    assert_eq!(hot_address("bnb", "4RdeYaBq"), None);
}

#[test]
fn the_names_a_payment_is_credited_under() {
    let token = |chain, c: &str| Asset::token(chain, Address::parse(chain, c).unwrap(), "T", 6);
    assert_eq!(
        intents_tokens(&token(
            Chain::Ethereum,
            "0xdAC17F958D2ee523a2206206994597C13D831ec7"
        )),
        [USDT]
    );
    assert_eq!(
        intents_tokens(&token(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")),
        [TRON_USDT_TOKEN]
    );
    // A Tron token whose name on the ledger is not known, and OP Mainnet: not asked about.
    let usdd = token(Chain::Tron, "TPYmHEhy5n8TCEfYGqW2rPxsghSfzghPDn");
    assert!(intents_tokens(&usdd).is_empty());
    assert!(intents_tokens(&Asset::native(Chain::Optimism)).is_empty());
    assert_eq!(
        intents_tokens(&Asset::native(Chain::Bitcoin)),
        ["nep141:nbtc.bridge.near", "nep141:btc.omft.near"]
    );
    assert_eq!(
        intents_tokens(&Asset::native(Chain::Base)),
        ["nep141:base.omft.near"]
    );
    // Each name taken apart is the coin again.
    for asset in [Asset::native(Chain::Arbitrum), Asset::native(Chain::Tron)] {
        for t in intents_tokens(&asset) {
            let coin = intents_coin(&t).unwrap();
            assert_eq!(intents_chain(&coin.chain), Some(asset.chain));
            assert_eq!(coin.contract, None);
        }
    }
}

/// The ledger says what an account held when a block began: a payment that came in before this
/// one in the same block is in none of its figures, only in the movements.
#[test]
fn another_payment_in_the_same_block_is_other_money() {
    let c = credit("P2", USDT, 20_000_000);
    let moves = [
        mv("P1", USDT, 10_000_000, 0, None),
        mv("P2", USDT, 20_000_000, 0, None),
        mv("W1", USDT, -10_000_000, 30_000_000, None),
    ];
    assert_eq!(follow_intents(&c, &moves, false), IntentsRun::Mixed);
    // One that had left again before this one came is not in the way.
    let moves = [
        mv("P1", USDT, 10_000_000, 0, None),
        mv("W1", USDT, -10_000_000, 0, None),
        mv("P2", USDT, 20_000_000, 0, None),
        mv("W2", USDT, -20_000_000, 20_000_000, None),
    ];
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[3], &[], false)
    );
}

/// Given for a swap in two parts of which one is settled: the other is still out.
#[test]
fn a_part_not_settled_yet_is_said_as_pending() {
    let c = credit("C", USDT, 100_000_000);
    let mut moves = vec![
        mv("C", USDT, 100_000_000, 0, None),
        mv("A", USDT, -50_000_000, 100_000_000, S),
        mv("B", USDT, -50_000_000, 50_000_000, S),
        mv("R1", TRON_USDT_TOKEN, 49_000_000, 0, S),
        mv("W1", TRON_USDT_TOKEN, -49_000_000, 49_000_000, None),
    ];
    assert_eq!(follow_intents(&c, &moves, false), followed(&[4], &[], true));
    assert_eq!(follow_intents(&c, &moves, true), IntentsRun::ReadOn);
    moves.push(mv("R2", TRON_USDT_TOKEN, 49_000_000, 0, S));
    moves.push(mv("W2", TRON_USDT_TOKEN, -49_000_000, 49_000_000, None));
    assert_eq!(
        follow_intents(&c, &moves, false),
        followed(&[4, 6], &[], false)
    );
}
