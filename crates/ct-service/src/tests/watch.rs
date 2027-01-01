//! Watched wallets (ADR-0199).

use super::*;
use crate::watch::{self, MAX_WATCHED};
use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, token};

/// The time between two checks, and what it takes to start the service.
const EVERY: u64 = watch::EVERY + 60;

fn place(chain: Chain, address: impl ToString) -> WatchPlace {
    WatchPlace {
        chain,
        address: address.to_string(),
    }
}

/// A chain on which wallet 1 pays, and is paid by others, at the times given.
fn paying(pays: &[(u32, u64, Vec<ct_core::Transfer>)]) -> MemoryAccount {
    MemoryAccount::new(pays.iter().map(|(n, time, transfers)| {
        let legs: Vec<_> = transfers
            .iter()
            .map(|t| (t.from.clone(), t.to.clone(), t.asset.clone(), t.amount.raw))
            .collect();
        let mut tx = atx(*n, u64::from(*n) + 100, 0, &eth(1), 21_000, &legs);
        for t in &mut tx.transfers {
            t.time = *time;
        }
        if let Some(b) = &mut tx.block {
            b.time = *time;
        }
        tx
    }))
}

fn leg(from: u16, to: u16, asset: ct_core::Asset, raw: u128) -> ct_core::Transfer {
    ct_core::Transfer {
        tx_hash: String::new(),
        index: 0,
        block_height: 0,
        tx_index: 0,
        time: 0,
        from: eth(from),
        to: eth(to),
        amount: ct_core::Amount::new(raw, asset.decimals),
        asset,
        kind: ct_core::TransferKind::Native,
    }
}

fn watching(dir: &std::path::Path, p: MemoryAccount) -> AppService {
    AppService::with_provider(
        Box::new(MemoryBitcoin::new([])),
        ServiceConfig::in_folder(dir),
        None,
    )
    .unwrap()
    .with_account_provider(Box::new(p))
}

fn usdt() -> ct_core::Asset {
    ct_core::Asset::well_known_tokens()
        .into_iter()
        .find(|a| a.chain == Chain::Ethereum && a.symbol == "USDT")
        .unwrap()
}

#[tokio::test]
async fn only_payments_out_after_the_wallet_was_put_on_the_list_are_said_and_once() {
    let now = now_secs();
    let p = paying(&[
        // Before it was watched.
        (1, now - 600, vec![leg(1, 2, ether(), 5)]),
        // Dust in, a token nobody knows, a payment of nothing, a payment to itself.
        (2, now + 60, vec![leg(9, 1, ether(), 7)]),
        (3, now + 70, vec![leg(1, 2, token(500), 1_000)]),
        (4, now + 80, vec![leg(1, 2, usdt(), 0)]),
        (5, now + 90, vec![leg(1, 1, ether(), 4)]),
        // Twice to one address in one transaction: one payment.
        (
            6,
            now + 100,
            vec![leg(1, 3, ether(), 10), leg(1, 3, ether(), 20)],
        ),
        (7, now + 2_000, vec![leg(1, 4, usdt(), 50)]),
    ]);
    let dir = temp_dir("watch");
    let s = watching(&dir, p);
    let v = s.watch_add(place(Chain::Ethereum, eth(1))).await.unwrap();
    assert_eq!((v.wallets.len(), v.wallets[0].moved), (1, 0));
    assert_eq!(v.wallets[0].coins, ["ETH", "USDT", "USDC"]);
    // Added twice: still one.
    let v = s.watch_add(place(Chain::Ethereum, eth(1))).await.unwrap();
    assert_eq!(v.wallets.len(), 1);

    // Not due yet: nothing is asked.
    let v = s.watch_check_at(false, now + EVERY - 180).await.unwrap();
    assert_eq!((v.new, v.wallets[0].moved), (0, 0));
    let v = s.watch_check_at(false, now + EVERY).await.unwrap();
    let w = &v.wallets[0];
    assert_eq!((v.new, w.moved, w.new, w.moves.len()), (1, 1, 1, 1));
    assert_eq!(w.moves[0].amount, 30);
    assert_eq!(w.moves[0].to, Some(eth(3).to_string()));
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains("\"amount\":\"30\""), "{json}");

    // Read again by the next check, and not counted twice; the later one is new.
    let v = s.watch_check_at(true, now + EVERY + 1).await.unwrap();
    assert_eq!((v.new, v.wallets[0].moved), (0, 1));
    let seen = s.watch_seen().unwrap();
    assert_eq!((seen.wallets[0].new, seen.wallets[0].moved), (0, 1));
    let v = s.watch_check_at(false, now + 3 * EVERY).await.unwrap();
    let w = &v.wallets[0];
    assert_eq!((v.new, w.moved, w.new), (1, 2, 1));
    assert_eq!(w.moves[0].asset.symbol, "USDT");

    // Kept over a restart.
    let again = watching(&dir, MemoryAccount::new([]));
    assert_eq!(again.watch_list().unwrap().wallets[0].moved, 2);
    let v = s.watch_remove(place(Chain::Ethereum, eth(1))).unwrap();
    assert!(v.wallets.is_empty());
}

#[tokio::test]
async fn a_check_without_an_answer_says_so_and_the_next_one_misses_nothing() {
    let now = now_secs();
    let pays = [(6, now + 100, vec![leg(1, 3, ether(), 10)])];
    let dir = temp_dir("watch-fails");
    let down = watching(&dir, paying(&pays).with_failing(&eth(1)));
    down.watch_add(place(Chain::Ethereum, eth(1)))
        .await
        .unwrap();
    let v = down.watch_check_at(true, now + 9_000).await.unwrap();
    let w = &v.wallets[0];
    assert!(w.problem.is_some());
    assert_eq!((w.moved, w.checked.unwrap() < now + 9_000), (0, true));
    // Hours later the source answers.
    let up = watching(&dir, paying(&pays));
    let v = up.watch_check_at(true, now + 20_000).await.unwrap();
    let w = &v.wallets[0];
    assert_eq!((w.moved, &w.problem), (1, &None));
    assert_eq!(w.checked, Some(now + 20_000));
}

#[tokio::test]
async fn a_bitcoin_wallet_is_watched_by_what_left_it() {
    let now = now_secs();
    let at = |mut t: ct_core::UtxoTx, time: u64| {
        t.block.as_mut().unwrap().time = time;
        t
    };
    let early = at(
        tx(
            &txid(1),
            100,
            &[(&txid(900), 0, &addr(1), 1_000)],
            &[(&addr(2), 900)],
        ),
        now - 60,
    );
    let service = |txs: Vec<ct_core::UtxoTx>, dir: &std::path::Path| {
        AppService::with_provider(
            Box::new(MemoryBitcoin::new(txs)),
            ServiceConfig::in_folder(dir),
            None,
        )
        .unwrap()
    };
    let dir = temp_dir("watch-btc");
    let s = service(vec![early.clone()], &dir);
    let tip = s.provider.tip_height().await.unwrap();
    s.watch_add(place(Chain::Bitcoin, addr(1))).await.unwrap();
    // Its miner's clock is an hour behind: it is later all the same. Change comes back to it.
    let later = at(
        tx(
            &txid(2),
            tip + 1,
            &[(&txid(901), 0, &addr(1), 50_000)],
            &[(&addr(3), 30_000), (&addr(1), 19_000)],
        ),
        now - 3_000,
    );
    // Paid out to two, and dust in.
    let two = at(
        tx(
            &txid(3),
            tip + 2,
            &[(&txid(902), 0, &addr(1), 9_000)],
            &[(&addr(3), 4_000), (&addr(4), 4_500)],
        ),
        now + 600,
    );
    let dust = at(
        tx(
            &txid(4),
            tip + 2,
            &[(&txid(903), 0, &addr(5), 900)],
            &[(&addr(1), 600)],
        ),
        now + 600,
    );
    let s = service(vec![early, later, two, dust], &dir);
    let v = s.watch_check_at(false, now + EVERY).await.unwrap();
    let w = &v.wallets[0];
    assert_eq!((v.new, w.moved), (2, 2));
    assert_eq!((w.moves[0].amount, w.moves[0].receivers), (9_000, 2));
    assert_eq!(w.moves[0].to, None);
    assert_eq!(
        w.moves[1].amount, 31_000,
        "what left it, without the change"
    );
    assert_eq!(w.moves[1].to, Some(addr(3).to_string()));
    let v = s.watch_check_at(false, now + 2 * EVERY).await.unwrap();
    assert_eq!((v.new, v.wallets[0].moved), (0, 2));
}

#[tokio::test]
async fn the_list_has_an_end_is_forgotten_and_a_damaged_one_is_not_written_over() {
    let dir = temp_dir("watch-list");
    let s = watching(&dir, MemoryAccount::new([]));
    for n in 0..MAX_WATCHED {
        s.watch_add(place(Chain::Ethereum, eth(n as u16 + 1)))
            .await
            .unwrap();
    }
    let e = s.watch_add(place(Chain::Ethereum, eth(900))).await;
    assert_eq!(e.unwrap_err().kind, ErrorKind::InvalidInput);
    assert!(s.watch_add(place(Chain::Ethereum, "nobody")).await.is_err());
    s.data_forget().unwrap();
    assert!(s.watch_list().unwrap().wallets.is_empty());
    assert!(!dir.join("watched.json.bak").exists());

    std::fs::write(dir.join("watched.json"), "{\"format\":").unwrap();
    let e = s.watch_list().unwrap_err().message;
    assert!(e.contains("cannot be read"), "{e}");
    assert!(s.watch_add(place(Chain::Ethereum, eth(1))).await.is_err());
    let kept = std::fs::read_to_string(dir.join("watched.json")).unwrap();
    assert_eq!(kept, "{\"format\":");
}
