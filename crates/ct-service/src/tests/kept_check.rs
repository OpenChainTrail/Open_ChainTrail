//! The check kept beside a saved trace (`cases/kept_check.rs`): handed out again only for
//! exactly the result and the facts it was made of, after a restart too, never through an export.

use ct_verify::{CheckScope, Tally, Verification};

use crate::cases::*;
use crate::views::{TraceRequest, TraceView, VerifyRequest};
use crate::{AppService, ServiceConfig};
use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};

fn service(dir: &std::path::Path) -> AppService {
    let t1 = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), 100_010_000)],
        &[(&addr(2), 100_000_000)],
    );
    AppService::with_provider(
        Box::new(MemoryBitcoin::new([t1])),
        ServiceConfig::in_folder(dir),
        None,
    )
    .unwrap()
}

fn request() -> serde_json::Value {
    serde_json::json!({"txid": txid(1), "vout": 0, "direction": "forward", "min_sats": 1, "check_addresses": false})
}

async fn trace(s: &AppService) -> TraceView {
    let req: TraceRequest = serde_json::from_value(request()).unwrap();
    s.btc_trace(req, &mut |_| {}).await.unwrap()
}

fn passed(at: u64) -> Verification {
    Verification {
        chain: ct_core::Chain::Bitcoin,
        sources: vec!["two".into()],
        verified_at: at,
        trace_tip: Some(100),
        transactions: Tally {
            checked: 1,
            proved: 1,
            ..Default::default()
        },
        spends: Default::default(),
        addresses: Default::default(),
        histories: Default::default(),
        findings: vec![],
        gaps: vec![],
        notes: vec![],
        requests: None,
        remade: None,
        scope: CheckScope::All,
    }
}

fn save(s: &AppService, view: serde_json::Value) -> VerifyRequest {
    let case = s
        .case_create(CaseCreateRequest {
            title: "Case".into(),
            notes: None,
        })
        .unwrap();
    let case = s
        .case_add_trace(CaseAddTraceRequest {
            id: case.id,
            kind: TraceKind::Bitcoin,
            request: request(),
            view,
            view_state: None,
            title: None,
            note: None,
        })
        .unwrap();
    VerifyRequest {
        case: Some(case.id),
        trace: Some(case.traces[0].id.clone()),
        ..Default::default()
    }
}

fn when(s: &AppService, r: &VerifyRequest) -> Option<u64> {
    s.verify_recall(r.clone()).map(|v| v.verified_at)
}

#[tokio::test]
async fn a_check_made_before_saving_is_kept_with_the_same_result_only() {
    let dir = tempfile::tempdir().unwrap();
    let s = service(dir.path());
    let t = trace(&s).await;
    let id = t.data.as_ref().unwrap().evidence.clone().unwrap();
    s.evidence.set_verification(&id, &passed(7));
    let view = serde_json::to_value(&t).unwrap();
    let same = save(&s, view.clone());
    assert_eq!(when(&s, &same), Some(7));
    // A result changed on its way to the case is not the one that was checked.
    let mut other = view;
    other["report"]["leads"][0]["title"] = serde_json::json!("Exchange X");
    let changed = save(&s, other);
    assert_eq!(when(&s, &changed), None);
    // The app started again: still there.
    drop(s);
    let s = service(dir.path());
    assert_eq!(when(&s, &same), Some(7));
}

#[tokio::test]
async fn a_kept_check_is_of_exactly_these_files() {
    let dir = tempfile::tempdir().unwrap();
    let s = service(dir.path());
    let t = trace(&s).await;
    let r = save(&s, serde_json::to_value(&t).unwrap());
    let (case, trace) = (r.case.clone().unwrap(), r.trace.clone().unwrap());
    let store = s.case_store().unwrap();
    let keep = |v: &Verification| {
        let of = store.checked_of(&case, &trace).unwrap().unwrap();
        store.keep_check(&case, &trace, &of, v).unwrap();
    };
    assert_eq!(when(&s, &r), None);
    // A check that confirmed nothing is none.
    keep(&Verification {
        transactions: Tally::default(),
        gaps: vec!["no source answered".into()],
        ..passed(1)
    });
    assert_eq!(when(&s, &r), None);
    keep(&passed(5));
    // A later one of the answer's facts only says less: the full one stays.
    keep(&Verification {
        scope: CheckScope::Answer,
        ..passed(6)
    });
    assert_eq!(when(&s, &r), Some(5));
    // What was on screen may change; it was not what was checked.
    s.case_update_trace(CaseUpdateTraceRequest {
        id: case.clone(),
        trace: trace.clone(),
        title: Some("Another title".into()),
        note: None,
        previous_note: None,
        view_state: Some(serde_json::json!({"lead": 1})),
        about: None,
    })
    .unwrap();
    assert_eq!(when(&s, &r), Some(5));

    // An export does not carry it, and an import has none: nobody checked it there.
    let export = s
        .case_export(crate::cases::CaseExportRequest {
            id: case.clone(),
            without_about: false,
        })
        .unwrap();
    let text = serde_json::to_string(&export).unwrap();
    assert!(!text.contains("chaintrail-check") && !text.contains("verification"));
    let copy = s
        .case_import(CaseImportRequest {
            bundle: serde_json::value::to_raw_value(&export).unwrap(),
        })
        .unwrap();
    let copied = VerifyRequest {
        case: Some(copy.id.clone()),
        trace: Some(copy.traces[0].id.clone()),
        ..Default::default()
    };
    assert_eq!(when(&s, &copied), None);

    // The result or its facts changed outside ChainTrail, or another version's check: none.
    let file = |name: &str| {
        store
            .dir()
            .join(&case)
            .join("traces")
            .join(format!("{trace}.{name}"))
    };
    for (name, from, to) in [
        ("json", "\"hops\":0", "\"hops\":9"),
        ("evidence.json", "100010000", "100010001"),
        ("check.json", "\"app_version\":\"", "\"app_version\":\"9"),
    ] {
        let before = std::fs::read_to_string(file(name)).unwrap();
        let after = before.replacen(from, to, 1);
        assert_ne!(before, after, "{name}");
        std::fs::write(file(name), &after).unwrap();
        assert_eq!(when(&s, &r), None, "{name}");
        std::fs::write(file(name), &before).unwrap();
        assert_eq!(when(&s, &r), Some(5), "{name}");
    }

    // A check that began on other files than the case holds now is not kept.
    let of = store.checked_of(&case, &trace).unwrap().unwrap();
    let facts = std::fs::read_to_string(file("evidence.json")).unwrap();
    std::fs::write(
        file("evidence.json"),
        facts.replacen("100010000", "100010001", 1),
    )
    .unwrap();
    store.keep_check(&case, &trace, &of, &passed(9)).unwrap();
    std::fs::write(file("evidence.json"), &facts).unwrap();
    assert_eq!(when(&s, &r), Some(5));

    s.case_remove_trace(CaseTraceRequest {
        id: case.clone(),
        trace: trace.clone(),
    })
    .unwrap();
    assert!(!file("check.json").exists());
}
