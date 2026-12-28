//! Finished traces shown again.

use super::*;

/// A finished trace is shown again from memory when its request comes back; a stopped
/// one never is, and "Forget my data" empties the list.
#[tokio::test]
async fn a_finished_trace_is_recalled_and_a_stopped_one_is_not() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
    let p = MemoryAccount::new((1..=6u32).map(|n| {
        atx(
            n,
            100 + u64::from(n),
            0,
            &eth(n as u16),
            21_000,
            &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
        )
    }));
    let s = service().with_account_provider(Box::new(p));
    let request = |hops: Option<u32>| AccountTraceRequest {
        more: Vec::new(),
        chain: Chain::Ethereum,
        hash: hash(1),
        to: eth(2).to_string(),
        token: None,
        direction: ct_trace::Direction::Forward,
        max_hops: hops,
        max_addresses: None,
        max_history: None,
        min_units: Some("1".into()),
        rule: None,
        check_addresses: Some(false),
        share_units: None,
        mixed_in: None,
        continued_from: None,
        as_of_height: None,
    };
    assert!(s.account_trace_recall(request(None)).is_none());
    let stop = std::sync::atomic::AtomicBool::new(false);
    s.account_trace_stoppable(
        request(None),
        &mut |_| stop.store(true, std::sync::atomic::Ordering::Relaxed),
        &stop,
    )
    .await
    .unwrap();
    assert!(s.account_trace_recall(request(None)).is_none());

    let go = std::sync::atomic::AtomicBool::new(false);
    let t = s
        .account_trace_stoppable(request(None), &mut |_| {}, &go)
        .await
        .unwrap();
    let again = s.account_trace_recall(request(None)).unwrap();
    assert_eq!(again.generated_at, t.generated_at);
    assert_eq!(
        serde_json::to_value(&again).unwrap(),
        serde_json::to_value(&t).unwrap()
    );
    // Another limit is another trace; so is the same request on Bitcoin's side.
    assert!(s.account_trace_recall(request(Some(2))).is_none());
    // The request as the UI sends it, optional fields left out, is the same request.
    let sent: AccountTraceRequest = serde_json::from_value(serde_json::json!({
        "chain": "ethereum", "hash": hash(1), "to": eth(2).to_string(),
        "direction": "forward", "min_units": "1", "check_addresses": false,
    }))
    .unwrap();
    assert!(s.account_trace_recall(sent).is_some());
    // Only the newest few are held.
    for hops in 1..=recent::MAX_RECENT as u32 {
        s.account_trace_stoppable(request(Some(hops)), &mut |_| {}, &go)
            .await
            .unwrap();
    }
    assert!(s.account_trace_recall(request(None)).is_none());
    assert!(s.account_trace_recall(request(Some(1))).is_some());
    // A result whose facts were checked is not dropped before unchecked ones.
    let checked = s.account_trace_recall(request(Some(1))).unwrap();
    let id = checked.data.as_ref().unwrap().evidence.clone().unwrap();
    s.evidence.set_check(
        &id,
        evidence::CheckTally {
            passed: true,
            confirmed: 1,
            wrong: 0,
            unverified: 0,
            gaps: 0,
            verified_at: 1,
            differs: false,
            scope: ct_verify::CheckScope::All,
            answer_passed: false,
            stopped: false,
        },
    );
    s.account_trace_stoppable(request(None), &mut |_| {}, &go)
        .await
        .unwrap();
    s.account_trace_stoppable(request(Some(40)), &mut |_| {}, &go)
        .await
        .unwrap();
    assert!(s.account_trace_recall(request(Some(1))).is_some());
    assert!(s.account_trace_recall(request(Some(2))).is_none());
    assert!(s.account_trace_recall(request(Some(3))).is_none());
    assert!(s.account_trace_recall(request(Some(4))).is_some());
    s.data_forget().unwrap();
    assert!(s.account_trace_recall(request(Some(1))).is_none());
}

/// A finished trace is still there when the app starts again, with the facts it read; a
/// file changed by hand is not shown, and "Forget my data" removes the files.
#[tokio::test]
async fn a_finished_trace_is_kept_across_a_restart() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
    let chain = || {
        MemoryAccount::new((1..=6u32).map(|n| {
            atx(
                n,
                100 + u64::from(n),
                0,
                &eth(n as u16),
                21_000,
                &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
            )
        }))
    };
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        AppService::new(ServiceConfig {
            recent: Some(dir.path().join("recent")),
            ..ServiceConfig::in_folder(dir.path())
        })
        .unwrap()
        .with_account_provider(Box::new(chain()))
    };
    let request = |hops: Option<u32>| -> AccountTraceRequest {
        serde_json::from_value(serde_json::json!({
            "chain": "ethereum", "hash": hash(1), "to": eth(2).to_string(),
            "direction": "forward", "min_units": "1", "check_addresses": false,
            "max_hops": hops,
        }))
        .unwrap()
    };
    let go = std::sync::atomic::AtomicBool::new(false);
    let files = || {
        std::fs::read_dir(dir.path().join("recent"))
            .unwrap()
            .count()
    };
    let traced = {
        let s = start();
        for hops in [None, Some(2)] {
            s.account_trace_stoppable(request(hops), &mut |_| {}, &go)
                .await
                .unwrap();
        }
        s.account_trace_recall(request(None)).unwrap()
    };
    assert_eq!(files(), 4, "a result and its facts for each");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode();
        assert_eq!(mode(&dir.path().join("recent")) & 0o777, 0o700);
        for f in std::fs::read_dir(dir.path().join("recent")).unwrap() {
            assert_eq!(mode(&f.unwrap().path()) & 0o777, 0o600);
        }
    }
    // Started again: the same result as it was traced, and its facts to verify.
    let s = start();
    let again = s.account_trace_recall(request(None)).unwrap();
    assert_eq!(
        serde_json::to_value(&again).unwrap(),
        serde_json::to_value(&traced).unwrap()
    );
    let id = again.data.as_ref().unwrap().evidence.clone().unwrap();
    assert!(s.evidence.get(&id).is_some());
    assert!(s.account_trace_recall(request(Some(3))).is_none());
    drop(s);
    // One result's amounts changed by hand: it is not shown and its files are gone; the
    // other still is.
    let changed = std::fs::read_dir(dir.path().join("recent"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .find(|p| {
            !p.to_string_lossy().ends_with(".facts.json")
                && std::fs::read_to_string(p)
                    .unwrap()
                    .contains("\"max_hops\":2")
        })
        .unwrap();
    let mut file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&changed).unwrap()).unwrap();
    let amount = file.pointer_mut("/account/report/seed_amount").unwrap();
    *amount = serde_json::json!(amount.as_str().map(|a| format!("{a}0")));
    std::fs::write(&changed, serde_json::to_vec(&file).unwrap()).unwrap();
    let s = start();
    assert!(s.account_trace_recall(request(Some(2))).is_none());
    assert!(s.account_trace_recall(request(None)).is_some());
    assert_eq!(files(), 2);
    // Forgotten: nothing in memory, nothing on disk, nothing at the next start.
    s.data_forget().unwrap();
    assert!(s.account_trace_recall(request(None)).is_none());
    assert_eq!(files(), 0);
    assert!(start().account_trace_recall(request(None)).is_none());
}

/// A stopped account trace keeps the chain tip in the facts it read, the same one its
/// result shows: without it "Verify facts" could never pass it (audit LA-3).
#[tokio::test]
async fn a_stopped_account_trace_keeps_its_tip_with_its_facts() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
    let p = MemoryAccount::new((1..=6u32).map(|n| {
        atx(
            n,
            100 + u64::from(n),
            0,
            &eth(n as u16),
            21_000,
            &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
        )
    }));
    let s = service().with_account_provider(Box::new(p));
    let stop = std::sync::atomic::AtomicBool::new(false);
    let t = s
        .account_trace_stoppable(
            AccountTraceRequest {
                more: Vec::new(),
                chain: Chain::Ethereum,
                hash: hash(1),
                to: eth(2).to_string(),
                token: None,
                direction: ct_trace::Direction::Forward,
                max_hops: None,
                max_addresses: None,
                max_history: None,
                min_units: Some("1".into()),
                rule: None,
                check_addresses: Some(false),
                share_units: None,
                mixed_in: None,
                continued_from: None,
                as_of_height: None,
            },
            // Stopped as soon as the trace reports progress.
            &mut |_| stop.store(true, std::sync::atomic::Ordering::Relaxed),
            &stop,
        )
        .await
        .unwrap();
    assert!(stop.load(std::sync::atomic::Ordering::Relaxed));
    let d = t.data.as_ref().unwrap();
    assert_eq!(d.tip_height, Some(206));
    let evidence::Evidence::Account { recording } = s
        .evidence
        .get(d.evidence.as_ref().unwrap())
        .unwrap()
        .as_ref()
        .clone()
    else {
        panic!("an account trace keeps account evidence");
    };
    assert_eq!(recording.tip_height, d.tip_height);
}

/// "Forget my data" pressed while a trace runs: the trace ends and is shown, and nothing of it is
/// kept, neither to be shown again nor on disk nor in the cache.
#[tokio::test]
async fn a_trace_running_while_the_data_is_forgotten_is_not_kept() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
    let dir = tempfile::tempdir().unwrap();
    let recent = dir.path().join("recent");
    let store = ct_store::Store::open_in_memory().unwrap();
    let txs = (1..=4u32).map(|n| {
        atx(
            n,
            100 + u64::from(n),
            0,
            &eth(n as u16),
            21_000,
            &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
        )
    });
    let mut s = AppService::with_provider(
        Box::new(ct_trace::testing::MemoryBitcoin::new([])),
        ServiceConfig {
            recent: Some(recent.clone()),
            ..ServiceConfig::in_folder(dir.path())
        },
        None,
    )
    .unwrap()
    .with_account_provider(Box::new(ct_store::CachedAccount::new(
        MemoryAccount::new(txs),
        store.clone(),
        ct_store::CachePolicy::default(),
    )));
    s.store = Some(store.clone());
    let request = || -> AccountTraceRequest {
        serde_json::from_value(serde_json::json!({
            "chain": "ethereum", "hash": hash(1), "to": eth(2).to_string(),
            "direction": "forward", "min_units": "1", "check_addresses": false,
        }))
        .unwrap()
    };
    let files = || std::fs::read_dir(&recent).map_or(0, Iterator::count);
    let go = std::sync::atomic::AtomicBool::new(false);
    let forgets = std::sync::atomic::AtomicBool::new(false);
    for press in [false, true] {
        forgets.store(press, std::sync::atomic::Ordering::Relaxed);
        let t = s
            .account_trace_stoppable(
                request(),
                &mut |_| {
                    if forgets.swap(false, std::sync::atomic::Ordering::Relaxed) {
                        s.data_forget().unwrap();
                    }
                },
                &go,
            )
            .await
            .unwrap();
        let data = t.data.unwrap();
        // The first time nothing is pressed, so that the check below can fail.
        assert_eq!(s.account_trace_recall(request()).is_none(), press);
        assert_eq!(files() == 0, press);
        assert_eq!(data.evidence.is_none(), press);
        assert_eq!(store.clear().unwrap() == 0, press);
    }
    // One traced afterwards is kept again, and the button pressed with nothing running lets its
    // facts go too, not only its files.
    let t = s
        .account_trace_stoppable(request(), &mut |_| {}, &go)
        .await
        .unwrap();
    let id = t.data.unwrap().evidence.unwrap();
    assert!(s.evidence.get(&id).is_some() && files() > 0);
    s.data_forget().unwrap();
    assert!(s.evidence.get(&id).is_none() && files() == 0);
}

/// The same for a Bitcoin trace.
#[tokio::test]
async fn a_bitcoin_trace_running_while_the_data_is_forgotten_is_not_kept() {
    use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let recent = dir.path().join("recent");
    let store = ct_store::Store::open_in_memory().unwrap();
    let paid = |n: u32| {
        let (before, payer, payee) = (txid(n - 1), addr(n as u8), addr(n as u8 + 1));
        let from = (before.as_str(), 0, &payer, 100_010_000);
        tx(
            &txid(n),
            100 + u64::from(n),
            &[from],
            &[(&payee, 100_000_000)],
        )
    };
    let mut s = AppService::with_provider(
        Box::new(ct_store::CachedBitcoin::new(
            MemoryBitcoin::new((1..=4).map(paid)),
            store.clone(),
            ct_store::CachePolicy::default(),
        )),
        ServiceConfig {
            recent: Some(recent.clone()),
            ..ServiceConfig::in_folder(dir.path())
        },
        None,
    )
    .unwrap();
    s.store = Some(store.clone());
    let request = || -> TraceRequest {
        serde_json::from_value(serde_json::json!({
            "txid": txid(1), "vout": 0, "direction": "forward", "min_sats": 1, "check_addresses": false,
        }))
        .unwrap()
    };
    let files = || std::fs::read_dir(&recent).map_or(0, Iterator::count);
    let forgets = AtomicBool::new(false);
    for press in [false, true] {
        forgets.store(press, Ordering::Relaxed);
        let t = s
            .btc_trace(request(), &mut |_| {
                if forgets.swap(false, Ordering::Relaxed) {
                    s.data_forget().unwrap();
                }
            })
            .await
            .unwrap();
        // The first time nothing is pressed, so that the check below can fail.
        assert_eq!(s.btc_trace_recall(request()).is_none(), press);
        assert_eq!(files() == 0, press);
        assert_eq!(t.data.unwrap().evidence.is_none(), press);
        assert_eq!(store.clear().unwrap() == 0, press);
    }
}
