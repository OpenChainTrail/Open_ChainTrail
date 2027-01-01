//! Whose customer's deposit address a typed address likely is (ADR-0190).

use super::*;
use ct_core::{AccountTx, Address, Confidence};
use ct_trace::account::testing::{MemoryAccount, atx, eth, ether};

/// Two wallets that the built-in names give to different exchanges.
const KRAKEN: &str = "0x267be1c1d684f78cb4f6a176c4911b741e4ffdc0";
const KRAKENS: [&str; 8] = [
    KRAKEN,
    "0x0a869d79a7052c7f1b55a8ebabbea3420f0d1e13",
    "0x2910543af39aba0cd09dbb2d50200b3e800a63d2",
    "0x29728d0efd284d85187362faa2d4d76c2cfc2612",
    "0x43984d578803891dfa9706bdeee6078d80cfc79e",
    "0x53d284357ec70ce289d6d64134dfac8e511c8a3d",
    "0x66c57bf505a85a74609d2c83e94aabb26d691e1f",
    "0x89e51fa8ca5d66cd220baed62ed01e8951aa7c40",
];
const BINANCE: &str = "0x28c6c06298d514db089934071355e5743bf21d60";
/// "Huobi (HTX)" in one list, "Huobi" with a number in another.
const HTX: &str = "0x28ffe35688ffffd0659aee2e34778b0ae4e193ad";
/// Named as an exchange's too, but a bridge that people pay from their own wallets.
const BRIDGE: &str = "0x604dd02d620633ae427888d41bfd15e38483736e";

fn at(hex: &str) -> Address {
    Address::parse(Chain::Ethereum, hex).unwrap()
}

/// One payment, in thousandths of an ether, that is its transaction's only movement, free of fees.
fn pays(n: u32, from: Address, to: Address, thousandths: u128) -> AccountTx {
    let amount = thousandths * 1_000_000_000_000_000;
    atx(
        n,
        100 + u64::from(n),
        0,
        &from,
        0,
        &[(from.clone(), to, ether(), amount)],
    )
}

async fn said(chain: MemoryAccount) -> Option<(String, Confidence)> {
    service()
        .with_account_provider(Box::new(chain))
        .account_whose(AccountPlaceRequest {
            chain: Chain::Ethereum,
            address: eth(2).to_string(),
        })
        .await
        .unwrap()
        .map(|w| (w.entity, w.confidence))
}

#[tokio::test]
async fn an_address_that_forwards_all_it_gets_to_one_exchange_is_its_deposit_address() {
    let once = || {
        vec![
            pays(1, eth(1), eth(2), 5_000),
            pays(2, eth(2), at(KRAKEN), 5_000),
        ]
    };
    // Once is what a person who empties a wallet does too: a possibility.
    let low = said(MemoryAccount::new(once())).await.unwrap();
    assert_eq!(low, ("Kraken".to_string(), Confidence::Low));
    let mut twice = once();
    twice.push(pays(3, eth(3), eth(2), 7_000));
    twice.push(pays(4, eth(2), at(KRAKEN), 7_000));
    let sure = said(MemoryAccount::new(twice.clone())).await.unwrap();
    assert_eq!(sure.0, "Kraken");
    assert!(sure.1 >= Confidence::Medium);
    // A contract speaks for itself, by its code: somebody else signed for what it paid.
    let mut contract = twice.clone();
    for t in contract.iter_mut().filter(|t| t.from == eth(2)) {
        t.from = eth(8);
    }
    assert_eq!(said(MemoryAccount::new(contract.clone())).await, None);
    // One that can only hand on is a deposit address, even after one payment.
    contract.truncate(2);
    let code = ct_heuristics::whose::WHOSE_FORWARDERS[0];
    let forwards = MemoryAccount::new(contract).with_code(&eth(2), code);
    assert_eq!(said(forwards).await.unwrap().1, Confidence::Medium);
    // A payment to another exchange, to somebody without a name, or of a part: unknown.
    for (to, amount) in [(at(BINANCE), 900), (eth(9), 900), (at(KRAKEN), 400)] {
        let mut other = twice.clone();
        other.push(pays(5, eth(1), eth(2), 9_000));
        other.push(pays(6, eth(2), to, amount));
        assert_eq!(said(MemoryAccount::new(other)).await, None);
    }
}

#[tokio::test]
async fn a_service_is_one_however_its_labels_spell_it_and_its_ether_is_for_fees() {
    let moves = vec![
        pays(1, at(HTX), eth(2), 300),
        pays(2, eth(1), eth(2), 5_000),
        pays(3, eth(2), at(HTX), 5_000),
        pays(4, eth(1), eth(2), 2_000),
        pays(5, eth(2), at(HTX), 2_000),
    ];
    let sure = said(MemoryAccount::new(moves)).await.unwrap();
    assert!(sure.0.starts_with("Huobi") && sure.1 == Confidence::Medium);
}

#[tokio::test]
async fn an_address_that_paid_nobody_or_nobody_known_stays_unknown() {
    let only_in = vec![pays(1, eth(1), eth(2), 5_000)];
    assert_eq!(said(MemoryAccount::new(only_in)).await, None);
    let nameless = vec![
        pays(1, eth(1), eth(2), 5_000),
        pays(2, eth(2), eth(9), 5_000),
    ];
    assert_eq!(said(MemoryAccount::new(nameless)).await, None);
    let bridged = vec![
        pays(1, eth(1), eth(2), 5_000),
        pays(2, eth(2), at(BRIDGE), 5_000),
    ];
    assert_eq!(said(MemoryAccount::new(bridged)).await, None);
}

#[tokio::test]
async fn other_tokens_it_moved_itself_say_it_too_and_a_coin_it_never_called_does_not() {
    let token = |n, from: Address, to: Address, signer: Address| {
        let paid = (from, to, ct_trace::account::testing::token(77), 5_000);
        atx(n, 100 + u64::from(n), 0, &signer, 0, &[paid])
    };
    let by = |signer: Address| {
        vec![
            token(1, eth(1), eth(2), eth(1)),
            token(2, eth(2), at(KRAKEN), signer.clone()),
            token(3, eth(2), at(KRAKEN), signer),
            // What makes it an account: it signed something.
            pays(4, eth(2), eth(9), 1),
        ]
    };
    let said_of = async |moves| said(MemoryAccount::new(moves)).await;
    let kraken = Some(("Kraken".to_string(), Confidence::Medium));
    assert_eq!(said_of(by(eth(2))).await, kraken);
    // One that never moved any ether or dollars is asked too.
    assert_eq!(said_of(by(eth(2))[..3].to_vec()).await, kraken);
    // Somebody else made these: a made-up token may say anything of anyone.
    assert_eq!(said_of(by(eth(8))).await, None);
    // More ether went to somebody else than fees leave behind.
    let mut other = by(eth(2));
    other.push(pays(5, eth(2), eth(9), 900));
    assert_eq!(said_of(other).await, None);
}

/// A customer's deposit address is emptied into few wallets; one that pays many may be the service's own.
#[tokio::test]
async fn one_that_pays_many_wallets_of_the_service_is_an_address_of_it() {
    let kind = async |wallets: usize| {
        let mut moves = Vec::new();
        for (n, w) in (0u32..).zip(&KRAKENS[..wallets]) {
            moves.push(pays(n * 2, eth(1), eth(2), 1_000));
            moves.push(pays(n * 2 + 1, eth(2), at(w), 1_000));
        }
        let asked = AccountPlaceRequest {
            chain: Chain::Ethereum,
            address: eth(2).to_string(),
        };
        let chain = Box::new(MemoryAccount::new(moves));
        let s = service().with_account_provider(chain);
        s.account_whose(asked)
            .await
            .unwrap()
            .map(|w| (w.entity, w.kind))
    };
    let kraken = |k| Some(("Kraken".to_string(), k));
    let most = ct_heuristics::whose::WHOSE_WALLETS_PAID_MOST;
    assert_eq!(kind(most).await, kraken(WhoseKind::Deposit));
    assert_eq!(kind(most + 1).await, kraken(WhoseKind::Address));
}

/// On Tron by its USDT payments alone; a company's own wallet is not said there.
#[tokio::test]
async fn a_tron_address_is_worked_out_by_its_usdt() {
    let tron = |a: &str| Address::parse(Chain::Tron, a).unwrap();
    // OKX's wallet, by its name; the others have none.
    let okx = tron("TDq3zUoRN2z4UktF7yKaQqejfwa9qjnYdM");
    let asked = tron("TBA6CypYJizwA9XdC7Ubgc5F1bxrQ7SqPt");
    let (one, two) = (
        tron("TWhM1wFtEbqMNXiffbhDFEmzuS7r4tGj2h"),
        tron("TCN77KWWyUyi2A4Cu7vrh5dnmRyvUuME1E"),
    );
    let usdt = tron("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");
    let usdt = ct_core::Asset::token(Chain::Tron, usdt, "USDT", 6);
    let pays = |n: u32, from: &Address, to: &Address| {
        let paid = (from.clone(), to.clone(), usdt.clone(), 500_000_000);
        atx(n, 100 + u64::from(n), 0, from, 0, &[paid])
    };
    let said = async |moves| {
        service()
            .with_account_provider(Box::new(MemoryAccount::new(moves).with_chain(Chain::Tron)))
            .account_whose(AccountPlaceRequest {
                chain: Chain::Tron,
                address: asked.to_string(),
            })
            .await
            .unwrap()
            .map(|w| (w.entity, w.kind, w.confidence))
    };
    let mut moves = vec![pays(1, &one, &asked), pays(2, &asked, &okx)];
    let named = |c| Some(("OKX".to_string(), WhoseKind::Deposit, c));
    assert_eq!(said(moves.clone()).await, named(Confidence::Low));
    moves.extend([pays(3, &one, &asked), pays(4, &asked, &okx)]);
    assert_eq!(said(moves.clone()).await, named(Confidence::Medium));
    moves.extend([pays(5, &one, &asked), pays(6, &asked, &two)]);
    assert_eq!(said(moves).await, None);
}

/// Twelve deposit addresses that are emptied into `eth(2)`, some of them also into Kraken's wallet.
fn emptied(also: u32) -> Vec<AccountTx> {
    let mut moves = Vec::new();
    for n in 0..12u32 {
        let deposit = eth(100 + n as u16);
        moves.push(pays(n * 10, deposit.clone(), eth(2), 1_000));
        if n < also {
            moves.push(pays(n * 10 + 1, deposit, at(KRAKEN), 1_000));
        }
    }
    // It pays somebody itself: a key runs it, and it is nobody's deposit address.
    moves.push(pays(900, eth(2), eth(9), 300));
    moves
}

#[tokio::test]
async fn a_wallet_deposit_addresses_of_one_company_are_emptied_into_is_the_companys_own() {
    let own = async |chain: MemoryAccount| {
        service()
            .with_account_provider(Box::new(chain))
            .account_whose(AccountPlaceRequest {
                chain: Chain::Ethereum,
                address: eth(2).to_string(),
            })
            .await
            .unwrap()
            .map(|w| (w.entity, w.kind, w.confidence))
    };
    let kraken = Some(("Kraken".to_string(), WhoseKind::Wallet, Confidence::Medium));
    assert_eq!(own(MemoryAccount::new(emptied(2))).await, kraken);
    // One may be chance.
    assert_eq!(own(MemoryAccount::new(emptied(1))).await, None);
    // Money both ways with one exchange says so without many payers; an address that pays only one other may
    // be a deposit address as well.
    let both = vec![
        pays(1, at(KRAKEN), eth(2), 2_000),
        pays(2, eth(2), at(KRAKEN), 2_000),
    ];
    let mut also = both.clone();
    also.push(pays(3, eth(2), eth(9), 100));
    let address = Some(("Kraken".to_string(), WhoseKind::Address, Confidence::Medium));
    assert_eq!(own(MemoryAccount::new(both)).await, address);
    assert_eq!(own(MemoryAccount::new(also)).await, kraken);
    // Too few payers to say anything by them.
    let few = emptied(9).into_iter().take(18);
    assert_eq!(own(MemoryAccount::new(few)).await, None);
    // Nobody signed for it: a contract, whose payments are its code's doing.
    let mut contract = emptied(4);
    contract.last_mut().unwrap().from = eth(8);
    assert_eq!(own(MemoryAccount::new(contract)).await, None);
    // A payer with a name is no deposit address, whatever else it paid.
    let named = emptied(0).into_iter().chain([
        pays(800, at(BINANCE), eth(2), 1_000),
        pays(801, at(BINANCE), at(KRAKEN), 1_000),
    ]);
    assert_eq!(own(MemoryAccount::new(named)).await, None);
}

/// What the page says of real addresses, one line each, to be read: it checks nothing. `CT_ADDRESSES`
/// names a file with an address a line; without it nothing is read. Needs `CT_ALCHEMY_KEY`.
/// `cargo test -p ct-service --lib tests::whose -- --ignored --nocapture`
#[tokio::test]
#[ignore = "reads live services; prints, checks nothing"]
async fn print_what_is_said_of_real_addresses() {
    let Ok(file) = std::env::var("CT_ADDRESSES") else {
        return;
    };
    let _units = ct_providers::allowance::watch("whose addresses", &[]);
    let http = ct_providers::default_http_client().unwrap();
    let key: Arc<dyn Fn() -> Option<String> + Send + Sync> =
        Arc::new(|| std::env::var("CT_ALCHEMY_KEY").ok());
    let chain = match std::env::var("CT_CHAIN").as_deref() {
        Ok("tron") => Chain::Tron,
        Ok("arbitrum") => Chain::Arbitrum,
        Ok("base") => Chain::Base,
        _ => Chain::Ethereum,
    };
    let s = if chain == Chain::Tron {
        ct_providers::set_trongrid_key(http.keys(), std::env::var("CT_TRONGRID_KEY").ok());
        service().with_account_provider(Box::new(ct_providers::tron_provider(http)))
    } else {
        let reader = ct_providers::evm_provider(chain, http, key).unwrap();
        service().with_account_provider(Box::new(reader))
    };
    for address in std::fs::read_to_string(file).unwrap().lines() {
        let start = std::time::Instant::now();
        let req = AccountPlaceRequest {
            chain,
            address: address.to_string(),
        };
        let said = s.account_whose(req).await;
        let failed = said
            .as_ref()
            .err()
            .map(|e| ct_providers::redact_ids(&e.to_string()));
        println!(
            "{}",
            serde_json::json!({"a": address, "r": said.ok().flatten(), "e": failed, "sec": start.elapsed().as_secs_f32()})
        );
    }
}
