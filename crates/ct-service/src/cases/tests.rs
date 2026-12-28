#![allow(
    clippy::too_many_lines,
    reason = "one case followed through its whole life per test"
)]

use super::*;
use crate::{AppService, ServiceConfig};
use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};
use serde_json::json;

fn store() -> (tempfile::TempDir, CaseStore) {
    let dir = tempfile::tempdir().unwrap();
    let s = CaseStore::new(dir.path().join("cases"));
    (dir, s)
}

fn create(s: &CaseStore, title: &str) -> CaseFile {
    s.create(CaseCreateRequest {
        title: title.into(),
        notes: None,
    })
    .unwrap()
}

/// A real trace from the service (two hops on an in-memory chain) and its request.
async fn btc_trace() -> (Value, Value) {
    let t1 = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), 100_010_000)],
        &[(&addr(2), 100_000_000)],
    );
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), 100_000_000)],
        &[(&addr(3), 99_990_000)],
    );
    let dir = tempfile::tempdir().unwrap();
    let s = AppService::with_provider(
        Box::new(MemoryBitcoin::new([t1, t2])),
        ServiceConfig::in_folder(dir.path()),
        None,
    )
    .unwrap();
    let request = json!({ "txid": txid(1), "vout": 0, "direction": "forward", "min_sats": 1, "check_addresses": false });
    let view = s
        .btc_trace(TraceRequest::deserialize(&request).unwrap(), &mut |_| {})
        .await
        .unwrap();
    (request, serde_json::to_value(view).unwrap())
}

fn add(s: &CaseStore, id: &str, request: &Value, view: &Value) -> Result<CaseFile> {
    s.add_trace(CaseAddTraceRequest {
        id: id.into(),
        kind: TraceKind::Bitcoin,
        request: request.clone(),
        view: view.clone(),
        view_state: Some(json!({ "lead": 0, "hideBp": 50, "simplify": true, "expanded": [] })),
        title: None,
        note: Some("first look".into()),
    })
}

#[test]
fn create_list_and_edit_notes() {
    let (_d, s) = store();
    assert!(
        s.list().cases.is_empty(),
        "no folder yet: no cases, no error"
    );
    let c = create(&s, "  Exchange hack  ");
    assert_eq!(c.title, "Exchange hack");
    assert!(c.id.len() == 17 && c.id.as_bytes()[4] == b'-', "{}", c.id);
    let other = create(&s, "Second");
    assert_ne!(c.id, other.id);
    let list = s.list();
    assert_eq!(list.cases.len(), 2);
    assert!(list.problems.is_empty());

    // Notes: saved with line breaks as \n.
    let c = s
        .update(CaseUpdateRequest {
            id: c.id.clone(),
            title: None,
            notes: Some("Victim: A\r\nReported 2026-11-01".into()),
            previous_notes: Some(String::new()),
            about: None,
        })
        .unwrap();
    assert_eq!(c.notes, "Victim: A\nReported 2026-11-01");
    assert_eq!(s.get(&c.id).unwrap().notes, c.notes);
    // Another window still had the old (empty) notes: refused, nothing written.
    let e = s
        .update(CaseUpdateRequest {
            id: c.id.clone(),
            title: None,
            notes: Some("overwrite".into()),
            previous_notes: Some(String::new()),
            about: None,
        })
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::Conflict);
    assert_eq!(s.get(&c.id).unwrap().notes, c.notes);
    // Nothing of the previous version stays on the disk, a copy an earlier program made included.
    let bak = s.dir().join(&c.id).join("case.json.bak");
    assert!(!bak.exists());
    std::fs::write(&bak, "old notes").unwrap();
    s.update(CaseUpdateRequest {
        id: c.id.clone(),
        title: None,
        notes: Some(c.notes.clone()),
        previous_notes: Some(c.notes.clone()),
        about: None,
    })
    .unwrap();
    assert!(!bak.exists());

    // Titles: required, one line, bounded; notes: no control characters.
    for bad in ["", "   ", "two\nlines", &"x".repeat(MAX_TITLE + 1)] {
        let e = s
            .create(CaseCreateRequest {
                title: bad.into(),
                notes: None,
            })
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput, "{bad:?}");
    }
    let e = s
        .update(CaseUpdateRequest {
            id: c.id.clone(),
            title: None,
            notes: Some("bell \u{7} and \u{202E}reversed".into()),
            previous_notes: None,
            about: None,
        })
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::InvalidInput);
    // Scripts that need joiners are fine (Persian uses U+200C).
    s.update(CaseUpdateRequest {
        id: c.id.clone(),
        title: Some("پرونده\u{200C}ها".into()),
        notes: None,
        previous_notes: None,
        about: None,
    })
    .unwrap();
}

#[test]
fn ids_are_folder_names_only() {
    let (_d, s) = store();
    for bad in ["", "..", "../x", "a/b", "a\\b", "A", "-x", &"a".repeat(65)] {
        assert_eq!(
            s.get(bad).unwrap_err().kind,
            ErrorKind::InvalidInput,
            "{bad:?}"
        );
    }
    assert_eq!(
        s.get("2026-01-01-abcdef").unwrap_err().kind,
        ErrorKind::NotFound
    );
    let c = create(&s, "x");
    for bad in ["", "t", "t01", "x1", "t1/../..", "t12345678901"] {
        assert_eq!(
            s.trace(&c.id, bad).unwrap_err().kind,
            ErrorKind::InvalidInput,
            "{bad:?}"
        );
    }
}

#[test]
fn a_wallet_too_busy_to_read_is_a_limit_not_an_unfinished_trace() {
    // The demo's trace whose address paid is read no further, saved as it is and with a read that
    // failed in its place.
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../app/ui/fixtures/synthetic-tron_trace_forward.json"
    ))
    .unwrap();
    let stopped = |detail: &str| {
        let mut v = recorded.clone();
        let leads = v["report"]["leads"].as_array_mut().unwrap();
        leads[0]["kind"] = json!({
            "kind": "unexplored",
            "stop": { "reason": "error", "detail": detail },
        });
        let r = &v["report"];
        let request = json!({
            "chain": "tron", "hash": r["seed_tx"], "to": r["seed_to"]["value"], "direction": "forward",
        });
        summarize("t1".into(), TraceKind::Account, &request, &v)
            .unwrap()
            .partial
    };
    assert!(!stopped(
        "the address has more than 2000 movements of USDT; raise the history limit"
    ));
    assert!(stopped("the data source did not answer"));
}

#[tokio::test]
async fn saved_traces_are_kept_as_produced() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    let c = add(&s, &c.id, &request, &view).unwrap();
    let e = &c.traces[0];
    assert_eq!(e.id, "t1");
    assert_eq!(e.kind, TraceKind::Bitcoin);
    assert_eq!(e.chain, Chain::Bitcoin);
    assert_eq!(e.seed, format!("{}:0", txid(1)));
    assert_eq!(e.seed_amount, "100000000");
    assert_eq!((e.symbol.as_str(), e.decimals), ("BTC", 8));
    assert_eq!(e.leads, 1);
    assert!(!e.partial);
    assert_eq!(e.note, "first look");
    assert!(e.title.starts_with("Forward from "), "{}", e.title);
    // The data record is summarised: chain tip and label data.
    assert_eq!(e.tip_height, Some(101));
    assert_eq!(
        e.label_digest.as_deref(),
        view["data"]["labels"]["digest"].as_str()
    );
    // Reopened exactly as it was saved, with what was on screen.
    let t = s.trace(&c.id, "t1").unwrap();
    assert_eq!(t.view, view);
    assert_eq!(t.request, request);
    assert_eq!(t.view_state.unwrap()["hideBp"], 50);
    assert_eq!(t.case_title, "Case");

    // A result that is not the request's trace is refused, and so is anything else.
    let mut other = request.clone();
    other["txid"] = json!(txid(2));
    assert_eq!(
        add(&s, &c.id, &other, &view).unwrap_err().kind,
        ErrorKind::InvalidInput
    );
    let mut backward = request.clone();
    backward["direction"] = json!("backward");
    assert!(add(&s, &c.id, &backward, &view).is_err());
    assert!(add(&s, &c.id, &request, &json!({ "report": 1 })).is_err());
    let e = s
        .add_trace(CaseAddTraceRequest {
            id: c.id.clone(),
            kind: TraceKind::Account,
            request: request.clone(),
            view: view.clone(),
            view_state: None,
            title: None,
            note: None,
        })
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::InvalidInput);
    assert_eq!(s.get(&c.id).unwrap().traces.len(), 1);

    // Notes on the trace, with the same conflict check; the result never changes.
    let c = s
        .update_trace(CaseUpdateTraceRequest {
            id: c.id.clone(),
            trace: "t1".into(),
            title: Some("Main route".into()),
            note: Some("asked Exchange X".into()),
            previous_note: Some("first look".into()),
            view_state: Some(json!({ "lead": 1 })),
            about: None,
        })
        .unwrap();
    assert_eq!(c.traces[0].title, "Main route");
    let e = s
        .update_trace(CaseUpdateTraceRequest {
            id: c.id.clone(),
            trace: "t1".into(),
            title: None,
            note: Some("x".into()),
            previous_note: Some("first look".into()),
            view_state: None,
            about: None,
        })
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::Conflict);
    let t = s.trace(&c.id, "t1").unwrap();
    assert_eq!(t.view, view);
    assert_eq!(t.view_state.unwrap()["lead"], 1);
    assert_eq!(t.entry.note, "asked Exchange X");
    // Only the newest copy of a saved trace is kept: no backup, and one an
    // earlier version left is removed at the next write.
    let bak = s.dir().join(&c.id).join("traces").join("t1.json.bak");
    assert!(!bak.exists());
    std::fs::write(&bak, b"old").unwrap();
    s.update_trace(CaseUpdateTraceRequest {
        id: c.id.clone(),
        trace: "t1".into(),
        title: None,
        note: None,
        previous_note: None,
        view_state: Some(json!({ "lead": 1 })),
        about: None,
    })
    .unwrap();
    assert!(!bak.exists());
    assert_eq!(s.trace(&c.id, "t1").unwrap().view, view);

    // Removed traces are gone, and their numbers are not reused.
    let c = add(&s, &c.id, &request, &view).unwrap();
    assert_eq!(c.traces[1].id, "t2");
    let c = s.remove_trace(&c.id, "t1").unwrap();
    assert_eq!(c.traces.len(), 1);
    assert!(!s.dir().join(&c.id).join("traces/t1.json").exists());
    assert_eq!(s.trace(&c.id, "t1").unwrap_err().kind, ErrorKind::NotFound);
    let c = add(&s, &c.id, &request, &view).unwrap();
    assert_eq!(c.traces[1].id, "t3");
}

#[test]
fn notes_on_addresses_and_transactions() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let note = |item: &str, target, text: &str, previous: Option<&str>| {
        s.annotate(CaseAnnotateRequest {
            id: c.id.clone(),
            chain: Chain::Bitcoin,
            target,
            item: item.into(),
            note: text.into(),
            previous: previous.map(Into::into),
        })
    };
    let a = "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa";
    let t = note(a, AnnotationTarget::Address, "Victim's wallet", Some("")).unwrap();
    assert_eq!(t.annotations.len(), 1);
    // Written as reports write it: lowercase transaction ids.
    let t = note(
        &txid(5).to_uppercase(),
        AnnotationTarget::Transaction,
        "ransom paid",
        None,
    )
    .unwrap();
    assert_eq!(t.annotations[1].item, txid(5));
    // Changing a note checks what it replaces.
    let e = note(a, AnnotationTarget::Address, "Suspect", Some("")).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Conflict);
    let t = note(
        a,
        AnnotationTarget::Address,
        "Victim's wallet (confirmed)",
        Some("Victim's wallet"),
    )
    .unwrap();
    assert_eq!(t.annotations[0].note, "Victim's wallet (confirmed)");
    // An empty note removes it.
    let t = note(a, AnnotationTarget::Address, "  ", None).unwrap();
    assert_eq!(t.annotations.len(), 1);
    assert_eq!(t.annotations[0].target, AnnotationTarget::Transaction);
    // Not an address of the chain, or not a transaction id: refused.
    assert!(
        note(
            "0x0000000000000000000000000000000000000001",
            AnnotationTarget::Address,
            "x",
            None
        )
        .is_err()
    );
    assert!(note("abc", AnnotationTarget::Transaction, "x", None).is_err());
}

#[test]
fn two_writers_do_not_lose_each_others_notes() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let threads: Vec<_> = (0..8u32)
        .map(|i| {
            let s = s.clone();
            let id = c.id.clone();
            std::thread::spawn(move || {
                // On a slow disk the eighth may be told to try again, which loses nothing: it does.
                for left in (0..5).rev() {
                    match s.annotate(CaseAnnotateRequest {
                        id: id.clone(),
                        chain: Chain::Bitcoin,
                        target: AnnotationTarget::Transaction,
                        item: txid(i),
                        note: format!("note {i}"),
                        previous: None,
                    }) {
                        Ok(_) => return,
                        Err(e) if left > 0 && e.message.contains("try again") => {}
                        Err(e) => panic!("{e:?}"),
                    }
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(s.get(&c.id).unwrap().annotations.len(), 8);
}

#[tokio::test]
async fn export_and_import() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    s.update(CaseUpdateRequest {
        id: c.id.clone(),
        title: None,
        notes: Some("notes".into()),
        previous_notes: None,
        about: None,
    })
    .unwrap();
    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    add(&s, &c.id, &request, &view).unwrap();
    s.remove_trace(&c.id, "t1").unwrap();
    s.annotate(CaseAnnotateRequest {
        id: c.id.clone(),
        chain: Chain::Bitcoin,
        target: AnnotationTarget::Transaction,
        item: txid(1),
        note: "seed".into(),
        previous: None,
    })
    .unwrap();
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    assert_eq!(bundle["format"], EXPORT_FORMAT);
    assert_eq!(bundle["traces"].as_array().unwrap().len(), 1);

    // On another computer: a new case with everything in it.
    let (_d2, other) = store();
    let imported = other.import(bundle.clone()).unwrap();
    assert_eq!(imported.title, "Case");
    assert_eq!(imported.notes, "notes");
    assert_eq!(imported.created_at, c.created_at);
    assert_eq!(imported.traces.len(), 1);
    assert_eq!(imported.traces[0].id, "t2", "trace ids are kept");
    assert_eq!(imported.next_trace, 3, "t1 is never reused");
    assert_eq!(imported.annotations[0].note, "seed");
    let t = other.trace(&imported.id, "t2").unwrap();
    assert_eq!(t.view, view);
    assert_eq!(t.request, request);
    // Marked as the file's until its facts pass a check on this computer; the case's own
    // traces never are.
    assert!(imported.traces[0].imported);
    assert!(!s.get(&c.id).unwrap().traces[0].imported);
    assert!(
        !serde_json::to_string(&s.get(&c.id).unwrap())
            .unwrap()
            .contains("imported")
    );
    other.mark_checked(&imported.id, "t2").unwrap();
    assert!(!other.get(&imported.id).unwrap().traces[0].imported);
    // Still known as imported: its facts were checked here, its result is the file's.
    assert!(other.get(&imported.id).unwrap().traces[0].imported_checked);
    assert!(!s.get(&c.id).unwrap().traces[0].imported_checked);
    // Importing twice gives two cases (never replaces one).
    let again = s.import(bundle.clone()).unwrap();
    assert_ne!(again.id, c.id);
    assert_eq!(s.list().cases.len(), 2);

    // Not an export, a newer format, or a damaged trace: refused, nothing created.
    let (_d3, empty) = store();
    assert!(empty.import(json!({ "format": "something" })).is_err());
    let mut newer = bundle.clone();
    newer["version"] = json!(CASE_VERSION + 1);
    let e = empty.import(newer).unwrap_err();
    assert!(e.message.contains("newer version"), "{}", e.message);
    let mut damaged = bundle.clone();
    damaged["traces"][0]["view"]["report"]["seed"] = json!(format!("{}:0", txid(7)));
    assert!(empty.import(damaged).is_err());
    let mut missing = bundle;
    missing["traces"] = json!([]);
    assert!(empty.import(missing).is_err());
    assert!(empty.list().cases.is_empty());
    assert!(
        std::fs::read_dir(empty.dir())
            .map(|d| d.count())
            .unwrap_or(0)
            == 0
    );
}

/// A trace whose graph does not hang together is never saved, never imported, and, damaged on
/// disk later, is refused in plain words with what to do instead of reaching the page
/// (before: a tampered trace drew "Cannot read properties of undefined").
#[tokio::test]
async fn a_damaged_trace_is_refused_in_plain_words() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    let mut broken = view.clone();
    broken["graph"]["edges"][0]["source"] = json!("an address the graph does not hold");
    let e = add(&s, &c.id, &request, &broken).unwrap_err();
    assert_eq!(
        e.message,
        "This trace was not saved: its result is damaged: a link of its graph leads to a point \
         the graph does not hold."
    );
    assert!(s.get(&c.id).unwrap().traces.is_empty());

    // Saved sound, then changed on disk: opening it says so and what to do.
    add(&s, &c.id, &request, &view).unwrap();
    let file = s.dir().join(&c.id).join("traces/t1.json");
    let sound = std::fs::read(&file).unwrap();
    let mut saved: Value = serde_json::from_slice(&sound).unwrap();
    saved["view"]["graph"]["edges"][0]["target"] = json!("elsewhere");
    std::fs::write(&file, serde_json::to_vec(&saved).unwrap()).unwrap();
    let e = s.trace(&c.id, "t1").unwrap_err();
    assert_eq!(e.kind, ErrorKind::InvalidInput);
    assert!(
        e.message.starts_with(
            "The saved trace t1 cannot be opened: its file is damaged or was changed outside OpenChainTrail (a link of its graph"
        ),
        "{}",
        e.message
    );
    assert!(
        e.message.contains("Run it again from the case page"),
        "{}",
        e.message
    );
    // Cut short, or not a trace at all: the same words, the reader's own in brackets.
    for bytes in [
        &sound[..sound.len() / 2],
        br#"{"format":"chaintrail-case-trace","version":1}"#.as_slice(),
        br#"{"format":"something else"}"#.as_slice(),
    ] {
        std::fs::write(&file, bytes).unwrap();
        let e = s.trace(&c.id, "t1").unwrap_err();
        assert!(
            e.message
                .starts_with("The saved trace t1 cannot be opened: its file is damaged"),
            "{}",
            e.message
        );
    }
    // The rest of the case still opens, and the trace can be removed.
    assert_eq!(s.get(&c.id).unwrap().traces.len(), 1);
    s.remove_trace(&c.id, "t1").unwrap();

    // An exported case with a damaged trace is not imported, and says which trace.
    add(&s, &c.id, &request, &view).unwrap();
    let mut bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    bundle["traces"][0]["view"]["graph"]["nodes"][0]["lead"] = json!({ "index": 99, "kind": { "kind": "endpoint" }, "title": "x", "amount": 1, "confidence": "low", "others": [] });
    let (_d2, other) = store();
    let e = other.import(bundle).unwrap_err();
    assert!(
        e.message.starts_with(
            "This case file is damaged or was changed after it was exported, so nothing was imported: its trace t2: its result is damaged: a point of its graph names a lead"
        ),
        "{}",
        e.message
    );
    assert!(other.list().cases.is_empty());
}

/// A trace whose amounts were changed by hand hangs together but does not add up: it is never
/// saved, never imported and never opened (ADR-0088 part B; one lead's
/// amount raised in an exported case, and the trace once imported and printed 113% of its seed).
#[tokio::test]
async fn a_trace_whose_amounts_do_not_add_up_is_refused() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    let raised = |v: &Value| {
        let mut v = v.clone();
        let a = v["report"]["leads"][0]["amount"].as_u64().unwrap();
        v["report"]["leads"][0]["amount"] = json!(a + 10 * 100_000_000);
        v
    };
    let e = add(&s, &c.id, &request, &raised(&view)).unwrap_err();
    assert_eq!(
        e.message,
        "This trace was not saved: its amounts do not add up: its leads, fees and small \
         branches come to 11 BTC, while it traced 1 BTC."
    );

    // An exported case changed so: nothing is imported, and the words say which trace.
    add(&s, &c.id, &request, &view).unwrap();
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    let mut changed = bundle.clone();
    changed["traces"][0]["view"] = raised(&bundle["traces"][0]["view"]);
    let (_d2, other) = store();
    let e = other.import(changed).unwrap_err();
    assert_eq!(e.kind, ErrorKind::InvalidInput);
    assert!(
        e.message.starts_with(
            "This case file is damaged or was changed after it was exported, so nothing was \
             imported: its trace t1: its amounts do not add up: its leads, fees and small \
             branches come to 11 BTC, while it traced 1 BTC"
        ),
        "{}",
        e.message
    );
    assert!(other.list().cases.is_empty());
    // The graph changed to match the lead is caught too: it is drawn from the report.
    let mut both = bundle.clone();
    let mut v = raised(&bundle["traces"][0]["view"]);
    v["report"]["stats"]["fees"] = json!(0);
    let lead = v["report"]["leads"][0]["amount"].as_u64().unwrap();
    v["report"]["leads"][0]["amount"] = json!(lead - 10 * 100_000_000 + 10_000);
    v["report"]["leads"][0]["certain"] = v["report"]["leads"][0]["amount"].clone();
    both["traces"][0]["view"] = v;
    let e = other.import(both).unwrap_err();
    assert!(
        e.message
            .contains("its amounts do not add up: its graph shows "),
        "{}",
        e.message
    );
    // The same case unchanged imports.
    other.import(bundle).unwrap();
    assert_eq!(other.list().cases.len(), 1);

    // Saved sound, then changed on disk: opening it refuses it and says what to do.
    let file = s.dir().join(&c.id).join("traces/t1.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    saved["view"] = raised(&saved["view"]);
    std::fs::write(&file, serde_json::to_vec(&saved).unwrap()).unwrap();
    let e = s.trace(&c.id, "t1").unwrap_err();
    assert_eq!(e.kind, ErrorKind::InvalidInput);
    assert!(
        e.message.starts_with(
            "The saved trace t1 cannot be opened: its file is damaged or was changed outside \
             OpenChainTrail (its amounts do not add up: its leads, fees and small branches come to \
             11 BTC, while it traced 1 BTC). Run it again"
        ),
        "{}",
        e.message
    );
}

/// The same for an account trace: amounts in the seed asset, exact to the base unit.
#[test]
fn an_account_trace_whose_amounts_do_not_add_up_is_refused() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/ui/fixtures/tron_trace_sdny.json");
    let view: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let r = &view["report"];
    let request = json!({ "chain": r["chain"], "hash": r["seed_tx"], "to": r["seed_to"]["value"], "direction": r["direction"] });
    let save = |view: &Value| {
        s.add_trace(CaseAddTraceRequest {
            id: c.id.clone(),
            kind: TraceKind::Account,
            request: request.clone(),
            view: view.clone(),
            view_state: None,
            title: None,
            note: None,
        })
    };
    let mut changed = view.clone();
    let a: u128 = changed["report"]["leads"][0]["seed_equivalent"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    // One base unit more (a millionth of a USDT).
    changed["report"]["leads"][0]["seed_equivalent"] = json!((a + 1).to_string());
    let e = save(&changed).unwrap_err();
    assert!(
        e.message.starts_with(
            "This trace was not saved: its amounts do not add up: its leads, fees and small \
             branches come to "
        ) && e.message.contains(" USDT, while it traced "),
        "{}",
        e.message
    );
    save(&view).unwrap();
    let file = s.dir().join(&c.id).join("traces/t1.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    saved["view"] = changed;
    std::fs::write(&file, serde_json::to_vec(&saved).unwrap()).unwrap();
    let e = s.trace(&c.id, "t1").unwrap_err();
    assert!(
        e.message.contains("(its amounts do not add up: "),
        "{}",
        e.message
    );
}

#[test]
fn damaged_and_newer_cases_are_reported_not_hidden() {
    let (_d, s) = store();
    let good = create(&s, "Good");
    let bad = create(&s, "Bad");
    let newer = create(&s, "Newer");
    std::fs::write(s.dir().join(&bad.id).join("case.json"), b"{ not json").unwrap();
    let path = s.dir().join(&newer.id).join("case.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    v["version"] = json!(CASE_VERSION + 1);
    std::fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
    let list = s.list();
    assert_eq!(list.cases.len(), 1);
    assert_eq!(list.cases[0].id, good.id);
    assert_eq!(list.problems.len(), 2, "{:?}", list.problems);
    assert!(list.problems.iter().any(|p| p.contains("damaged")));
    assert!(list.problems.iter().any(|p| p.contains("newer version")));
    // A case written by a newer version is not changed either.
    assert!(
        s.update(CaseUpdateRequest {
            id: newer.id.clone(),
            title: Some("x".into()),
            notes: None,
            previous_notes: None,
            about: None,
        })
        .is_err()
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap(),
        v
    );
}

#[test]
fn deleted_cases_are_gone() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    s.delete(&c.id).unwrap();
    assert_eq!(s.get(&c.id).unwrap_err().kind, ErrorKind::NotFound);
    assert_eq!(s.delete(&c.id).unwrap_err().kind, ErrorKind::NotFound);
    assert!(s.list().cases.is_empty());
    assert_eq!(std::fs::read_dir(s.dir()).unwrap().count(), 0);
}

/// Every trace the UI was recorded with (real and synthetic) can be saved in a case: the
/// views read as the engine's own types.
#[test]
fn ui_fixture_traces_can_be_saved() {
    let (_d, s) = store();
    let c = create(&s, "Fixtures");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/ui/fixtures");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let path = e.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.contains("_trace") || !name.ends_with(".json") {
            continue;
        }
        let view: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let r = &view["report"];
        let (kind, request) = match r.get("chain").and_then(Value::as_str) {
            Some(chain) => (
                TraceKind::Account,
                json!({ "chain": chain, "hash": r["seed_tx"], "to": r["seed_to"]["value"], "direction": r["direction"] }),
            ),
            None => (
                TraceKind::Bitcoin,
                json!({ "txid": &r["seed"].as_str().unwrap()[..64], "direction": r["direction"] }),
            ),
        };
        s.add_trace(CaseAddTraceRequest {
            id: c.id.clone(),
            kind,
            request,
            view: view.clone(),
            view_state: None,
            title: None,
            note: None,
        })
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        n += 1;
    }
    assert!(n >= 10, "{n} fixtures");
    let c = s.get(&c.id).unwrap();
    assert!(
        c.traces
            .iter()
            .any(|t| t.chain == Chain::Tron && t.symbol == "USDT")
    );
    assert!(
        c.traces
            .iter()
            .any(|t| t.chain == Chain::Ethereum && t.direction == Direction::Backward)
    );
    assert!(
        c.traces
            .iter()
            .any(|t| t.title.starts_with("Backward on Ethereum from 0x")),
        "{:?}",
        c.traces.iter().map(|t| &t.title).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn workspace_remembers_the_trace_left_open() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    // Never opened: empty, not an error.
    let w = s.workspace(&c.id).unwrap();
    assert_eq!(w.format, WORKSPACE_FORMAT);
    assert!(w.last_trace.is_none() && w.view_state.is_none() && w.updated_at == 0);

    let set = |trace: &str, view: Option<Value>| {
        s.set_workspace(CaseWorkspaceRequest {
            id: c.id.clone(),
            last_trace: trace.into(),
            view_state: view,
        })
    };
    // Only a trace the case holds, and only a plain trace id.
    assert_eq!(set("t1", None).unwrap_err().kind, ErrorKind::NotFound);
    assert_eq!(set("../x", None).unwrap_err().kind, ErrorKind::InvalidInput);

    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    add(&s, &c.id, &request, &view).unwrap();
    let screen = json!({ "lead": 1, "hideBp": 0, "simplify": false, "expanded": ["g1"] });
    let w = set("t2", Some(screen.clone())).unwrap();
    assert!(w.updated_at > 0);
    let w = s.workspace(&c.id).unwrap();
    assert_eq!(w.last_trace.as_deref(), Some("t2"));
    assert_eq!(w.view_state, Some(screen));
    // The case itself is not changed by it.
    let before = std::fs::read(s.dir().join(&c.id).join("case.json")).unwrap();
    set("t1", None).unwrap();
    assert_eq!(
        before,
        std::fs::read(s.dir().join(&c.id).join("case.json")).unwrap()
    );

    // Too large a screen state is refused.
    let big = json!({ "x": "a".repeat(MAX_VIEW_STATE + 1) });
    assert_eq!(
        set("t1", Some(big)).unwrap_err().kind,
        ErrorKind::InvalidInput
    );

    // A trace removed since is forgotten.
    s.remove_trace(&c.id, "t1").unwrap();
    let w = s.workspace(&c.id).unwrap();
    assert!(w.last_trace.is_none() && w.view_state.is_none());

    // A damaged or newer workspace file reads as empty; the case still opens.
    let path = s.dir().join(&c.id).join("workspace.json");
    std::fs::write(&path, b"{ not json").unwrap();
    assert!(s.workspace(&c.id).unwrap().last_trace.is_none());
    std::fs::write(
        &path,
        json!({ "format": WORKSPACE_FORMAT, "version": 99, "last_trace": "t2" }).to_string(),
    )
    .unwrap();
    assert!(s.workspace(&c.id).unwrap().last_trace.is_none());
    assert!(s.get(&c.id).is_ok());

    // No such case.
    assert_eq!(
        s.workspace("2026-01-01-ffffff").unwrap_err().kind,
        ErrorKind::NotFound
    );
}

fn finding_req(id: &str, finding: Option<&str>, records: Vec<RecordRef>) -> CaseFindingRequest {
    CaseFindingRequest {
        id: id.into(),
        finding: finding.map(Into::into),
        previous_updated_at: None,
        title: "Possible common control".into(),
        observation: "Three wallets pay the same deposit address.".into(),
        records,
        assessment: "They may belong to one operator.".into(),
        confidence: Some(FindingConfidence::Moderate),
        limitations: "A shared deposit address does not show common ownership.".into(),
        questions: "Ask the exchange.".into(),
    }
}

fn kinds(s: &CaseStore, id: &str) -> Vec<ActivityKind> {
    s.activity(CaseActivityRequest {
        id: id.into(),
        subject: None,
        limit: Some(500),
        skip: None,
        kind: None,
    })
    .unwrap()
    .entries
    .iter()
    .rev()
    .map(|e| e.kind)
    .collect()
}

#[tokio::test]
async fn findings_keep_observation_and_assessment_apart_and_their_history() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    add(&s, &c.id, &request, &view).unwrap();

    let records = vec![
        RecordRef::Address {
            chain: Chain::Bitcoin,
            address: addr(2).to_string(),
        },
        RecordRef::Transaction {
            chain: Chain::Bitcoin,
            txid: txid(1).to_uppercase(),
        },
        RecordRef::Lead {
            trace: "t1".into(),
            lead: 0,
        },
        RecordRef::Trace { trace: "t2".into() },
    ];
    let case = s
        .save_finding(finding_req(&c.id, None, records.clone()))
        .unwrap();
    let f = &case.findings[0];
    assert_eq!(f.id, "f1");
    // Findings are version 2's; 3 only with details for a report (`written_version`).
    assert_eq!(case.version, 2);
    assert_eq!(
        f.records[1],
        RecordRef::Transaction {
            chain: Chain::Bitcoin,
            txid: txid(1)
        },
        "normalised as trace reports write it"
    );
    assert_eq!(f.observation, "Three wallets pay the same deposit address.");
    assert_eq!(f.assessment, "They may belong to one operator.");
    assert_eq!(f.confidence, Some(FindingConfidence::Moderate));

    // Records that do not exist, or are not records, are refused.
    let bad = |r: RecordRef| {
        s.save_finding(finding_req(&c.id, None, vec![r]))
            .unwrap_err()
            .kind
    };
    assert_eq!(
        bad(RecordRef::Trace { trace: "t9".into() }),
        ErrorKind::NotFound
    );
    assert_eq!(
        bad(RecordRef::Lead {
            trace: "t1".into(),
            lead: 10_000
        }),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        bad(RecordRef::Finding {
            finding: "f1".into()
        }),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        bad(RecordRef::Address {
            chain: Chain::Bitcoin,
            address: "not an address".into()
        }),
        ErrorKind::InvalidInput
    );
    let mut untitled = finding_req(&c.id, None, vec![]);
    untitled.title = "  ".into();
    assert!(s.save_finding(untitled).is_err());

    // A change made from an older copy is refused; one from the current copy is kept, with
    // the version it replaced in the log.
    let mut stale = finding_req(&c.id, Some("f1"), records.clone());
    stale.previous_updated_at = Some(f.updated_at + 99);
    stale.assessment = "Changed".into();
    assert_eq!(s.save_finding(stale).unwrap_err().kind, ErrorKind::Conflict);
    let mut edit = finding_req(&c.id, Some("f1"), records.clone());
    edit.previous_updated_at = Some(f.updated_at);
    edit.assessment = "They probably belong to one operator.".into();
    edit.confidence = None;
    let case = s.save_finding(edit).unwrap();
    assert!(case.findings[0].updated_at > f.updated_at);
    let history = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: Some("finding:f1".into()),
            limit: None,
            skip: None,
            kind: None,
        })
        .unwrap();
    assert_eq!(history.total, 2);
    assert_eq!(history.entries[0].kind, ActivityKind::FindingChanged);
    let before: Finding =
        serde_json::from_value(history.entries[0].previous.clone().unwrap()).unwrap();
    assert_eq!(before.assessment, "They may belong to one operator.");
    assert_eq!(before.confidence, Some(FindingConfidence::Moderate));

    // A saved trace removed: the finding keeps its reference (shown as gone), and can still be
    // edited with it; a new reference to it is refused.
    s.remove_trace(&c.id, "t2").unwrap();
    let case = s.get(&c.id).unwrap();
    assert!(
        case.findings[0]
            .records
            .contains(&RecordRef::Trace { trace: "t2".into() })
    );
    let mut keep = finding_req(&c.id, Some("f1"), records.clone());
    keep.title = "Renamed".into();
    assert!(s.save_finding(keep).is_ok());
    assert_eq!(
        s.save_finding(finding_req(
            &c.id,
            None,
            vec![RecordRef::Trace { trace: "t2".into() }]
        ))
        .unwrap_err()
        .kind,
        ErrorKind::NotFound
    );

    // Bookmarks: on a finding and an address; the same thing twice is refused.
    let bm = |name: &str, target: RecordRef| {
        s.add_bookmark(CaseBookmarkRequest {
            id: c.id.clone(),
            name: name.into(),
            target,
            note: String::new(),
        })
    };
    bm(
        "The finding",
        RecordRef::Finding {
            finding: "f1".into(),
        },
    )
    .unwrap();
    let case = bm(
        "Deposit address",
        RecordRef::Address {
            chain: Chain::Bitcoin,
            address: addr(3).to_string(),
        },
    )
    .unwrap();
    assert_eq!(case.bookmarks.len(), 2);
    assert_eq!(case.bookmarks[1].id, "b2");
    assert!(
        bm(
            "Again",
            RecordRef::Address {
                chain: Chain::Bitcoin,
                address: addr(3).to_string()
            }
        )
        .is_err()
    );
    s.remove_bookmark(CaseBookmarkIdRequest {
        id: c.id.clone(),
        bookmark: "b2".into(),
    })
    .unwrap();

    // Removing the finding keeps its last version in the log; ids are never reused.
    s.remove_finding(CaseFindingIdRequest {
        id: c.id.clone(),
        finding: "f1".into(),
    })
    .unwrap();
    let case = s.save_finding(finding_req(&c.id, None, vec![])).unwrap();
    assert_eq!(case.findings[0].id, "f2");
    assert_eq!(
        case.bookmarks[0].target,
        RecordRef::Finding {
            finding: "f1".into()
        },
        "a bookmark on a removed finding stays, shown as gone"
    );

    assert_eq!(
        kinds(&s, &c.id),
        vec![
            ActivityKind::CaseCreated,
            ActivityKind::TraceSaved,
            ActivityKind::TraceSaved,
            ActivityKind::FindingAdded,
            ActivityKind::FindingChanged,
            ActivityKind::TraceRemoved,
            ActivityKind::FindingChanged,
            ActivityKind::BookmarkAdded,
            ActivityKind::BookmarkAdded,
            ActivityKind::BookmarkRemoved,
            ActivityKind::FindingRemoved,
            ActivityKind::FindingAdded,
        ]
    );
    // Without a subject, earlier versions are not sent, only whether there is one.
    let all = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: None,
            limit: Some(3),
            skip: Some(1),
            kind: None,
        })
        .unwrap();
    assert_eq!(all.entries.len(), 3);
    assert_eq!(all.total, 12);
    assert_eq!(all.entries[0].kind, ActivityKind::FindingRemoved);
    assert!(all.entries[0].restorable && all.entries[0].previous.is_none());
}

#[test]
fn notes_keep_their_earlier_versions_and_the_ui_logs_only_reports() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let notes = |text: &str| {
        s.update(CaseUpdateRequest {
            id: c.id.clone(),
            title: None,
            notes: Some(text.into()),
            previous_notes: None,
            about: None,
        })
        .unwrap()
    };
    notes("first");
    notes("second");
    notes("second"); // unchanged: not logged
    let h = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: Some("notes".into()),
            limit: None,
            skip: None,
            kind: None,
        })
        .unwrap();
    assert_eq!(h.total, 2);
    assert_eq!(h.entries[0].previous, Some(json!("first")));
    assert_eq!(h.entries[1].previous, Some(json!("")));

    let note = |text: &str| {
        s.annotate(CaseAnnotateRequest {
            id: c.id.clone(),
            chain: Chain::Bitcoin,
            target: AnnotationTarget::Address,
            item: addr(1).to_string(),
            note: text.into(),
            previous: None,
        })
        .unwrap()
    };
    note("victim");
    note("victim's wallet");
    note("");
    let subject = format!("note:bitcoin:address:{}", addr(1));
    let h = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: Some(subject),
            limit: None,
            skip: None,
            kind: None,
        })
        .unwrap();
    let k: Vec<_> = h.entries.iter().map(|e| e.kind).collect();
    assert_eq!(
        k,
        vec![
            ActivityKind::NoteRemoved,
            ActivityKind::NoteChanged,
            ActivityKind::NoteWritten
        ]
    );
    assert_eq!(h.entries[0].previous, Some(json!("victim's wallet")));

    // The UI logs a report it saved; it cannot write other kinds of entry.
    s.log(CaseLogRequest {
        id: c.id.clone(),
        kind: ActivityKind::ReportMade,
        text: "Case report saved (PDF)".into(),
    })
    .unwrap();
    assert!(
        s.log(CaseLogRequest {
            id: c.id.clone(),
            kind: ActivityKind::TraceSaved,
            text: "x".into(),
        })
        .is_err()
    );

    // A damaged line is counted, never hides the rest.
    let path = s.dir().join(&c.id).join("activity.jsonl");
    let mut text = std::fs::read(&path).unwrap();
    text.extend_from_slice(b"{ cut by a power lo");
    std::fs::write(&path, text).unwrap();
    let all = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: None,
            limit: None,
            skip: None,
            kind: None,
        })
        .unwrap();
    assert_eq!(all.damaged, 1);
    assert_eq!(all.entries[0].kind, ActivityKind::ReportMade);

    // Entries of one kind about every subject, in one pass: the same entries, newest first, as
    // asking subject by subject, and the same damaged count.
    let reports = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: None,
            limit: None,
            skip: None,
            kind: Some(ActivityKind::ReportMade),
        })
        .unwrap();
    assert_eq!(reports.damaged, 1);
    assert!(reports.total >= 1);
    assert!(
        reports
            .entries
            .iter()
            .all(|e| e.kind == ActivityKind::ReportMade)
    );
    let want: Vec<_> = all
        .entries
        .iter()
        .filter(|e| e.kind == ActivityKind::ReportMade)
        .map(|e| (e.at, e.subject.clone(), e.text.clone()))
        .collect();
    let got: Vec<_> = reports
        .entries
        .iter()
        .map(|e| (e.at, e.subject.clone(), e.text.clone()))
        .collect();
    assert_eq!(got, want);
}

#[tokio::test]
async fn findings_and_bookmarks_travel_with_an_export() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    add(&s, &c.id, &request, &view).unwrap();
    s.save_finding(finding_req(
        &c.id,
        None,
        vec![RecordRef::Lead {
            trace: "t2".into(),
            lead: 0,
        }],
    ))
    .unwrap();
    s.add_bookmark(CaseBookmarkRequest {
        id: c.id.clone(),
        name: "Lead".into(),
        target: RecordRef::Lead {
            trace: "t2".into(),
            lead: 0,
        },
        note: "look again".into(),
    })
    .unwrap();
    s.remove_trace(&c.id, "t1").unwrap();
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    assert_eq!(bundle["version"], json!(2));

    let (_d2, other) = store();
    let imported = other.import(bundle.clone()).unwrap();
    assert_eq!(imported.findings, s.get(&c.id).unwrap().findings);
    assert_eq!(imported.bookmarks, s.get(&c.id).unwrap().bookmarks);
    assert_eq!((imported.next_finding, imported.next_bookmark), (2, 2));
    assert_eq!(
        kinds(&other, &imported.id),
        vec![ActivityKind::CaseImported]
    );

    // A finding resting on another finding, or a malformed address, is refused.
    let mut bad = bundle.clone();
    bad["case"]["findings"][0]["records"] = json!([{ "kind": "finding", "finding": "f1" }]);
    assert!(other.import(bad).is_err());
    let mut bad = bundle;
    bad["case"]["bookmarks"][0]["target"] =
        json!({ "kind": "address", "chain": "bitcoin", "address": "nope" });
    assert!(other.import(bad).is_err());
}

#[test]
fn version_1_cases_open_and_are_written_as_version_2() {
    let (_d, s) = store();
    let c = create(&s, "Old");
    let path = s.dir().join(&c.id).join("case.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    for k in ["findings", "bookmarks", "next_finding", "next_bookmark"] {
        v.as_object_mut().unwrap().remove(k);
    }
    v["version"] = json!(1);
    std::fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
    let old = s.get(&c.id).unwrap();
    assert!(old.findings.is_empty() && old.next_finding == 1);
    let case = s.save_finding(finding_req(&c.id, None, vec![])).unwrap();
    assert_eq!(case.version, 2);
    assert_eq!(case.findings[0].id, "f1");
}

fn search(
    s: &CaseStore,
    query: &str,
    case: Option<&str>,
    limit: Option<usize>,
) -> Result<CaseSearchView> {
    s.search(CaseSearchRequest {
        query: query.into(),
        case: case.map(Into::into),
        limit,
    })
}

#[tokio::test]
async fn search_finds_text_and_ids_across_cases_and_says_where() {
    let (_d, s) = store();
    let (request, view) = btc_trace().await;
    let a = create(&s, "Colonial ransom");
    add(&s, &a.id, &request, &view).unwrap();
    s.annotate(CaseAnnotateRequest {
        id: a.id.clone(),
        chain: Chain::Bitcoin,
        target: AnnotationTarget::Address,
        item: addr(3).to_string(),
        note: "Deposit at\nBinance, per subpoena".into(),
        previous: None,
    })
    .unwrap();
    let mut f = finding_req(
        &a.id,
        None,
        vec![RecordRef::Lead {
            trace: "t1".into(),
            lead: 0,
        }],
    );
    f.title = "Funds reached BINANCE".into();
    s.save_finding(f).unwrap();
    s.add_bookmark(CaseBookmarkRequest {
        id: a.id.clone(),
        name: "Peel start".into(),
        target: RecordRef::Address {
            chain: Chain::Bitcoin,
            address: addr(2).to_string(),
        },
        note: String::new(),
    })
    .unwrap();
    let b = create(&s, "Second case");
    s.update(CaseUpdateRequest {
        id: b.id.clone(),
        title: None,
        notes: Some("Binance answered on 3 May.".into()),
        previous_notes: None,
        about: None,
    })
    .unwrap();

    // Words: every case (the most recently changed first: both changed this second here, so
    // by id), each hit naming its case and place, in the order of the case page.
    let v = search(&s, "binance", None, None).unwrap();
    assert_eq!(v.cases, 2);
    assert!(!v.searched_trace_data);
    let of = |title: &str| -> Vec<SearchField> {
        v.hits
            .iter()
            .filter(|h| h.case_title == title)
            .map(|h| h.field)
            .collect()
    };
    assert_eq!(
        of("Colonial ransom"),
        [SearchField::FindingTitle, SearchField::Note]
    );
    assert_eq!(of("Second case"), [SearchField::CaseNotes]);
    let note = v
        .hits
        .iter()
        .find(|h| h.field == SearchField::Note)
        .unwrap();
    assert_eq!(
        (note.before.as_str(), note.matched.as_str()),
        ("Deposit at ", "Binance")
    );
    assert_eq!(note.chain, Some(Chain::Bitcoin));
    assert_eq!(
        note.target,
        Some(RecordRef::Address {
            chain: Chain::Bitcoin,
            address: addr(3).to_string()
        })
    );
    let finding = v
        .hits
        .iter()
        .find(|h| h.field == SearchField::FindingTitle)
        .unwrap();
    assert_eq!(
        finding.target,
        Some(RecordRef::Finding {
            finding: "f1".into()
        })
    );

    // An id: the note and bookmark on it, the trace it started from, and the traces whose
    // data holds it (each trace once).
    let v = search(&s, &addr(2).to_string(), None, None).unwrap();
    assert!(v.searched_trace_data);
    let fields: Vec<SearchField> = v.hits.iter().map(|h| h.field).collect();
    assert_eq!(
        fields,
        [SearchField::BookmarkTarget, SearchField::TraceData]
    );
    assert_eq!(
        v.hits[1].target,
        Some(RecordRef::Trace { trace: "t1".into() })
    );
    let v = search(&s, &txid(1).to_uppercase(), None, None).unwrap();
    let fields: Vec<SearchField> = v.hits.iter().map(|h| h.field).collect();
    assert_eq!(fields, [SearchField::TraceSeed]);
    let v = search(&s, &txid(2), None, None).unwrap();
    let fields: Vec<SearchField> = v.hits.iter().map(|h| h.field).collect();
    assert_eq!(fields, [SearchField::TraceData]);
    assert!(search(&s, &txid(77), None, None).unwrap().hits.is_empty());

    // One case only; a limit says when there was more; too short a query is refused.
    let v = search(&s, "binance", Some(&b.id), None).unwrap();
    assert_eq!((v.cases, v.hits.len()), (1, 1));
    let v = search(&s, "binance", None, Some(1)).unwrap();
    assert!(v.truncated && v.hits.len() == 1);
    assert_eq!(
        search(&s, " b ", None, None).unwrap_err().kind,
        ErrorKind::InvalidInput
    );

    // A case that cannot be read is named, not silently skipped.
    std::fs::write(s.dir.join(&b.id).join("case.json"), "{").unwrap();
    let v = search(&s, "binance", None, None).unwrap();
    assert_eq!(v.cases, 1);
    assert_eq!(v.problems.len(), 1);
}

/// Counters from a file are never trusted past what an id can carry, and never wrap round
/// to numbers in use.
#[tokio::test]
async fn counters_out_of_range_are_refused_and_never_wrap() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    s.save_finding(finding_req(&c.id, None, vec![])).unwrap();
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    for field in ["next_trace", "next_finding", "next_bookmark"] {
        for n in [u64::from(u32::MAX), 1_000_000_001] {
            let mut bad = bundle.clone();
            bad["case"][field] = json!(n);
            let e = s.import(bad).unwrap_err();
            assert!(e.message.contains("counters are out of range"), "{e}");
        }
    }
    // The last number an id can carry is used once; then the case is full, and t1 is as it was.
    let mut last = bundle.clone();
    last["case"]["next_trace"] = json!(MAX_ID_NUMBER);
    last["case"]["next_finding"] = json!(MAX_ID_NUMBER + 1);
    let full = s.import(last).unwrap();
    let t1 = std::fs::read(s.dir().join(&full.id).join("traces/t1.json")).unwrap();
    let after = add(&s, &full.id, &request, &view).unwrap();
    assert_eq!(after.traces[1].id, format!("t{MAX_ID_NUMBER}"));
    let e = add(&s, &full.id, &request, &view).unwrap_err();
    assert!(e.message.contains("used all its trace numbers"), "{e}");
    let e = s
        .save_finding(finding_req(&full.id, None, vec![]))
        .unwrap_err();
    assert!(e.message.contains("used all its finding numbers"), "{e}");
    assert_eq!(s.get(&full.id).unwrap().traces.len(), 2);
    assert_eq!(
        std::fs::read(s.dir().join(&full.id).join("traces/t1.json")).unwrap(),
        t1
    );
    // A case.json whose counter is out of range is reported as damaged, not used.
    let path = s.dir().join(&c.id).join("case.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    v["next_trace"] = json!(u32::MAX);
    std::fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
    assert!(add(&s, &c.id, &request, &view).is_err());
    assert!(s.list().problems.iter().any(|p| p.contains("out of range")));
    // A counter set below the ids present never gives a number in use.
    v["next_trace"] = json!(1);
    std::fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
    let c = add(&s, &c.id, &request, &view).unwrap();
    assert_eq!(c.traces[1].id, "t2");
    assert_eq!(c.next_trace, 3);
}

/// A trace's files go only after the case no longer lists it, and nothing of it stays.
#[tokio::test]
async fn a_removal_that_cannot_be_written_keeps_the_trace() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    let traces = s.dir().join(&c.id).join("traces");
    s.fail_next_write
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(s.remove_trace(&c.id, "t1").is_err());
    assert_eq!(s.get(&c.id).unwrap().traces.len(), 1);
    assert_eq!(s.trace(&c.id, "t1").unwrap().view, view);
    s.export(&c.id, false).unwrap();
    // A removal that is written leaves no file of the trace.
    s.remove_trace(&c.id, "t1").unwrap();
    assert_eq!(std::fs::read_dir(&traces).unwrap().count(), 0);
    assert_eq!(kinds(&s, &c.id).last(), Some(&ActivityKind::TraceRemoved));
}

/// A record of facts that an import cannot keep is named in the import's log entry;
/// one written by a newer version likewise.
/// A case file with one field of the wrong type, a megabyte long: the parser copies the value
/// into its message, and the page froze printing a message that size. What the user reads is
/// short, and still says what the parser found and where.
#[tokio::test]
async fn a_huge_wrong_field_gives_a_short_error() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    let huge = "A".repeat(1 << 20);

    let mut bad = bundle.clone();
    bad["case"]["next_trace"] = json!(huge);
    let e = s.import(bad).unwrap_err();
    assert!(
        e.message
            .starts_with("This case file is damaged: invalid type: string")
    );
    assert!(e.message.contains("expected u32"), "{}", e.message);
    assert!(
        e.message.chars().count() < 260,
        "{} characters",
        e.message.len()
    );

    // A trace's request: refused when the trace is saved, in as few words.
    let mut req = request.clone();
    req["direction"] = json!(huge);
    let e = add(&s, &c.id, &req, &view).unwrap_err();
    assert!(e.message.contains("unknown variant"), "{}", e.message);
    assert!(
        e.message.chars().count() < 300,
        "{} characters",
        e.message.len()
    );
}

#[tokio::test]
async fn an_import_says_which_records_of_facts_it_did_not_keep() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    add(&s, &c.id, &request, &view).unwrap();
    let mut bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    let good = crate::evidence::Evidence::Bitcoin {
        recording: Default::default(),
    }
    .to_file();
    let mut newer: Value = serde_json::from_slice(&good).unwrap();
    newer["version"] = json!(crate::evidence::EVIDENCE_VERSION + 1);
    bundle["evidence"] = json!({ "t1": "{ cut", "t2": newer.to_string() });
    let imported = s.import(bundle.clone()).unwrap();
    assert!(s.read_evidence(&imported.id, "t1").unwrap().is_none());
    assert!(s.read_evidence(&imported.id, "t2").unwrap().is_none());
    let log = s
        .activity(CaseActivityRequest {
            id: imported.id.clone(),
            subject: None,
            limit: None,
            skip: None,
            kind: None,
        })
        .unwrap();
    let text = &log.entries[0].text;
    assert!(
        text.contains("traces t1, t2") && text.contains("not kept"),
        "{text}"
    );
    // Kept evidence is not mentioned.
    bundle["evidence"] = json!({ "t1": String::from_utf8(good).unwrap() });
    let imported = s.import(bundle).unwrap();
    assert!(s.read_evidence(&imported.id, "t1").unwrap().is_some());
    let log = s
        .activity(CaseActivityRequest {
            id: imported.id,
            subject: None,
            limit: None,
            skip: None,
            kind: None,
        })
        .unwrap();
    assert!(!log.entries[0].text.contains("not kept"));
}

/// An entry appended after a line cut short is a line of its own.
#[test]
fn an_entry_after_a_cut_line_is_still_read() {
    let (_d, s) = store();
    let c = create(&s, "Case");
    let path = s.dir().join(&c.id).join("activity.jsonl");
    let mut text = std::fs::read(&path).unwrap();
    text.extend_from_slice(br#"{"at":1,"kind":"case_ren"#);
    std::fs::write(&path, text).unwrap();
    s.update(CaseUpdateRequest {
        id: c.id.clone(),
        title: Some("Renamed".into()),
        notes: None,
        previous_notes: None,
        about: None,
    })
    .unwrap();
    let log = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: None,
            limit: None,
            skip: None,
            kind: None,
        })
        .unwrap();
    assert_eq!(log.damaged, 1);
    assert_eq!(log.entries.len(), 2, "{:?}", log.entries);
}

/// A cases folder that cannot be read is said, never shown as "no cases".
#[cfg(unix)]
#[test]
fn a_cases_folder_that_cannot_be_read_is_a_problem_not_an_empty_list() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, s) = store();
    create(&s, "Case");
    let mode = |m| std::fs::set_permissions(s.dir(), std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o000);
    // An administrator reads any folder: nothing to see then.
    let refused = std::fs::read_dir(s.dir()).is_err();
    let list = s.list();
    mode(0o700);
    if refused {
        assert!(list.cases.is_empty());
        assert_eq!(list.problems.len(), 1, "{:?}", list.problems);
        assert!(list.problems[0].contains("could not be read"));
    } else {
        assert_eq!(list.cases.len(), 1);
    }
}

/// A facts check's log entry that cannot be written is reported to the caller, which then
/// adds a note to the check, instead of being lost in the log file alone.
#[test]
fn an_activity_entry_not_written_is_reported() {
    let (_dir, s) = store();
    let c = create(&s, "Log");
    let entry = || ActivityEntry::new(ActivityKind::FactsVerified, "trace:t1", "checked");
    assert!(s.log_locked(&c.id, entry()));
    assert!(kinds(&s, &c.id).contains(&ActivityKind::FactsVerified));
    // The log cannot be appended to (a folder where the file should be).
    let other = create(&s, "Unwritable log");
    let path = s.case_dir(&other.id).unwrap().join("activity.jsonl");
    let _ = std::fs::remove_file(&path);
    std::fs::create_dir(&path).unwrap();
    assert!(!s.log_locked(&other.id, entry()));
    // No such case: nothing to lock.
    assert!(!s.log_locked("no-such-case", entry()));
}

/// Every file and folder the app creates for a case, the user's labels and the cache is
/// readable by its owner only, so a case folder copied elsewhere is not open to others
/// (PRIVACY.md says so).
#[cfg(unix)]
#[tokio::test]
async fn everything_created_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("app");
    let s = AppService::with_provider(
        Box::new(MemoryBitcoin::new([])),
        ServiceConfig::in_folder(&root),
        None,
    )
    .unwrap();
    let (request, view) = btc_trace().await;
    let case = s
        .case_create(CaseCreateRequest {
            title: "Case".into(),
            notes: None,
        })
        .unwrap();
    s.case_add_trace(CaseAddTraceRequest {
        id: case.id.clone(),
        kind: TraceKind::Bitcoin,
        request,
        view,
        view_state: None,
        title: None,
        note: None,
    })
    .unwrap();
    s.label_add(
        serde_json::from_value(json!({
            "address": addr(1).to_string(), "entity": "Mine", "category": "exchange", "confidence": "high"
        }))
        .unwrap(),
    )
    .unwrap();
    ct_store::Store::open(&root.join("cache.sqlite")).unwrap();
    let mut seen = 0;
    let mut todo = vec![root.clone()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let meta = e.metadata().unwrap();
            let mode = meta.permissions().mode() & 0o777;
            assert_eq!(mode & 0o077, 0, "{} is {mode:o}", e.path().display());
            seen += 1;
            if meta.is_dir() {
                todo.push(e.path());
            }
        }
    }
    // The case folder, its file, log and trace, the labels folder and file, the cache.
    assert!(seen >= 8, "{seen}");
}

#[test]
fn details_for_a_report_stay_in_the_case_file_and_raise_its_version_only_when_given() {
    let (_d, s) = store();
    let c = create(&s, "Theft");
    assert_eq!(c.version, 2);
    let about = CaseAbout {
        name: "  A. Person ".into(),
        reference: "REF-2026-0042".into(),
        own_address: "bc1qexample".into(),
        what_happened: "Sent to a fake exchange.\r\nNever came back.".into(),
    };
    let update = |about: CaseAbout| {
        s.update(CaseUpdateRequest {
            id: c.id.clone(),
            title: None,
            notes: None,
            previous_notes: None,
            about: Some(about),
        })
    };
    let changed = update(about.clone()).unwrap();
    assert_eq!(changed.about.name, "A. Person");
    assert_eq!(
        changed.about.what_happened,
        "Sent to a fake exchange.\nNever came back."
    );
    assert_eq!(changed.version, 3);
    let path = s.dir().join(&c.id).join("case.json");
    let file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(file["about"]["reference"], json!("REF-2026-0042"));
    // The log says that they changed, never what they are.
    let log = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: None,
            limit: Some(10),
            skip: None,
            kind: None,
        })
        .unwrap();
    let entry = &log.entries[0];
    assert_eq!(entry.kind, ActivityKind::ReportDetailsChanged);
    let logged = serde_json::to_string(&log.entries).unwrap();
    assert!(
        !logged.contains("Person")
            && !logged.contains("REF-2026")
            && !logged.contains("bc1qexample")
    );
    // The same again changes nothing and logs nothing.
    update(changed.about.clone()).unwrap();
    assert_eq!(
        kinds(&s, &c.id)
            .iter()
            .filter(|k| **k == ActivityKind::ReportDetailsChanged)
            .count(),
        1
    );
    // They go with an export and come back with an import.
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    assert_eq!(bundle["version"], json!(3));
    let (_d2, other) = store();
    assert_eq!(other.import(bundle).unwrap().about, changed.about);
    // A line break in a one-line field is refused; cleared, the case is version 2 again.
    let bad = CaseAbout {
        reference: "two\nlines".into(),
        ..CaseAbout::default()
    };
    assert!(update(bad).is_err());
    let cleared = update(CaseAbout::default()).unwrap();
    assert!(cleared.about.is_empty() && cleared.version == 2);
    let file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert!(file.get("about").is_none());
}

#[tokio::test]
async fn what_happened_with_one_payment_stays_with_its_trace() {
    let (_d, s) = store();
    let c = create(&s, "Two payments");
    let (request, view) = btc_trace().await;
    add(&s, &c.id, &request, &view).unwrap();
    add(&s, &c.id, &request, &view).unwrap();
    let set = |trace: &str, address: &str, story: &str| {
        s.update_trace(CaseUpdateTraceRequest {
            id: c.id.clone(),
            trace: trace.into(),
            title: None,
            note: None,
            previous_note: None,
            view_state: None,
            about: Some(CaseAbout {
                name: "A. Person".into(),
                reference: "REF-1".into(),
                own_address: address.into(),
                what_happened: story.into(),
            }),
        })
        .unwrap()
    };
    let one = set("t1", " bc1qfirst ", "The first payment.");
    // The name and reference are the case's; the address and the story only that trace's.
    assert_eq!(
        (one.about.name.as_str(), one.about.reference.as_str()),
        ("A. Person", "REF-1")
    );
    assert!(one.about.own_address.is_empty() && one.about.what_happened.is_empty());
    assert_eq!(one.traces[0].about.own_address, "bc1qfirst");
    assert!(one.traces[1].about.is_empty());
    assert_eq!(one.version, 5);
    let two = set("t2", "bc1qsecond", "The second payment.");
    assert_eq!(two.traces[0].about.what_happened, "The first payment.");
    assert_eq!(two.traces[1].about.what_happened, "The second payment.");
    // They go with an export; the log never says what they are.
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    let (_d2, other) = store();
    let back = other.import(bundle).unwrap();
    assert_eq!(back.traces[1].about, two.traces[1].about);
    // Left out where the person asks: neither the case's nor a trace's own, anywhere in the file.
    let bare = serde_json::to_string(&s.export(&c.id, true).unwrap()).unwrap();
    for word in ["A. Person", "REF-1", "bc1qfirst", "second payment"] {
        assert!(!bare.contains(word), "{word}");
    }
    let (_d3, third) = store();
    assert!(
        third
            .import(serde_json::from_str::<Value>(&bare).unwrap())
            .unwrap()
            .about
            .is_empty()
    );
    let log = s
        .activity(CaseActivityRequest {
            id: c.id.clone(),
            subject: None,
            limit: Some(20),
            skip: None,
            kind: None,
        })
        .unwrap();
    let logged = serde_json::to_string(&log.entries).unwrap();
    assert!(!logged.contains("bc1qfirst") && !logged.contains("second payment"));
    // Cleared, the case is written as an earlier ChainTrail still opens it.
    set("t1", "", "");
    assert_eq!(set("t2", "", "").version, 3);
}

/// A PNG's signature and IHDR chunk, then `fill` bytes (the header check reads only those).
fn png(w: u32, h: u32, fill: u8) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&w.to_be_bytes());
    v.extend_from_slice(&h.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, fill, fill, fill, fill]);
    v
}

fn snip(case: &str, trace: &str, lead: Option<usize>, bytes: &[u8]) -> CasePictureAddRequest {
    CasePictureAddRequest {
        id: case.into(),
        kind: PictureKind::View,
        trace: Some(trace.into()),
        view: Some("graph".into()),
        lead,
        follow: None,
        points: vec!["a:1x".into(), "a:1x".into(), "t2~a:2x".into()],
        shows: "Graph, lead 1 (an address at rest, 99.9% of the traced amount)".into(),
        words: "  The route I mean  ".into(),
        taken_at: None,
        data: crate::answers::base64(bytes),
        keep_details: false,
    }
}

#[tokio::test]
async fn pictures_are_kept_with_their_fingerprint_and_go_with_their_trace() {
    let (_d, s) = store();
    let (request, view) = btc_trace().await;
    let c = create(&s, "Pictures");
    let c = add(&s, &c.id, &request, &view).unwrap();
    assert_eq!(c.version, 2, "no pictures: still version 2");
    let bytes = png(40, 30, 7);
    let c = s.add_picture(snip(&c.id, "t1", Some(0), &bytes)).unwrap();
    assert_eq!(c.version, 4);
    let p = &c.pictures[0];
    assert_eq!((p.id.as_str(), p.width, p.height), ("p1", 40, 30));
    assert_eq!(p.format, PictureFormat::Png);
    assert_eq!(p.words, "The route I mean");
    assert_eq!(p.points, ["a:1x", "t2~a:2x"], "points listed once");
    assert_eq!(p.sha256, ct_providers::requests::sha256_hex(&bytes));
    let file = s.dir().join(&c.id).join("pictures").join("p1.png");
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    let got = s
        .picture_image(CasePictureIdRequest {
            id: c.id.clone(),
            picture: "p1".into(),
        })
        .unwrap();
    assert_eq!(
        got.data.as_deref(),
        Some(crate::answers::base64(&bytes).as_str())
    );

    // Refused: a lead the trace does not have, a view that is not a tab, no caption, not a
    // picture, a supplied one without words, a time to come.
    let leads = c.traces[0].leads;
    for bad in [
        snip(&c.id, "t1", Some(leads), &bytes),
        CasePictureAddRequest {
            view: Some("map".into()),
            ..snip(&c.id, "t1", None, &bytes)
        },
        CasePictureAddRequest {
            shows: " ".into(),
            ..snip(&c.id, "t1", None, &bytes)
        },
        CasePictureAddRequest {
            data: crate::answers::base64(b"GIF89a-not-a-png-picture"),
            ..snip(&c.id, "t1", None, &bytes)
        },
        CasePictureAddRequest {
            taken_at: Some(now() + 3_600),
            ..snip(&c.id, "t1", None, &bytes)
        },
        snip(&c.id, "t9", None, &bytes),
        CasePictureAddRequest {
            kind: PictureKind::Supplied,
            trace: None,
            view: None,
            lead: None,
            points: vec![],
            shows: String::new(),
            words: " ".into(),
            ..snip(&c.id, "t1", None, &bytes)
        },
    ] {
        assert!(s.add_picture(bad).is_err());
    }
    assert_eq!(
        s.get(&c.id).unwrap().pictures.len(),
        1,
        "nothing kept by a refusal"
    );

    // A supplied picture: only the investigator's words.
    let jpeg = [
        0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x02, 0x00, 0x03, 0x01, 0x01, 0x11, 0x00,
        0xff, 0xd9,
    ];
    let c = s
        .add_picture(CasePictureAddRequest {
            id: c.id.clone(),
            kind: PictureKind::Supplied,
            trace: None,
            view: None,
            lead: None,
            follow: None,
            points: vec![],
            shows: String::new(),
            words: "The exchange's reply of 3 March".into(),
            taken_at: None,
            data: crate::answers::base64(&jpeg),
            keep_details: false,
        })
        .unwrap();
    assert_eq!(c.pictures[1].format, PictureFormat::Jpeg);
    assert!(s.dir().join(&c.id).join("pictures").join("p2.jpg").exists());

    // Words, crop, part and printing change; the file never does.
    let upd = |req: CasePictureUpdateRequest| s.update_picture(req);
    let base = CasePictureUpdateRequest {
        id: c.id.clone(),
        picture: "p1".into(),
        words: None,
        previous_words: None,
        left_out: None,
        crop: None,
        whole: false,
        own: None,
    };
    let c = upd(CasePictureUpdateRequest {
        words: Some("Better words".into()),
        previous_words: Some("The route I mean".into()),
        crop: Some(PictureCrop {
            x: 4,
            y: 4,
            width: 20,
            height: 20,
        }),
        own: Some(true),
        left_out: Some(true),
        ..base.clone()
    })
    .unwrap();
    let p = &c.pictures[0];
    assert!(p.own && p.left_out && p.crop.is_some() && p.words == "Better words");
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "the file is as taken");
    assert!(matches!(
        upd(CasePictureUpdateRequest { words: Some("x".into()), previous_words: Some("stale".into()), ..base.clone() }),
        Err(e) if e.kind == ErrorKind::Conflict
    ));
    assert!(
        upd(CasePictureUpdateRequest {
            crop: Some(PictureCrop {
                x: 30,
                y: 0,
                width: 20,
                height: 20
            }),
            ..base.clone()
        })
        .is_err()
    );
    assert!(
        upd(CasePictureUpdateRequest {
            picture: "p2".into(),
            own: Some(true),
            ..base.clone()
        })
        .is_err()
    );
    let c = upd(CasePictureUpdateRequest {
        whole: true,
        ..base.clone()
    })
    .unwrap();
    assert!(c.pictures[0].crop.is_none());

    // The investigator's order.
    let c = s
        .add_picture(snip(&c.id, "t1", Some(0), &png(10, 10, 1)))
        .unwrap();
    let c = s
        .order_pictures(CasePicturesOrderRequest {
            id: c.id.clone(),
            pictures: vec!["p3".into(), "p1".into()],
        })
        .unwrap();
    assert_eq!(c.pictures[2].place, Some(1));
    assert_eq!(c.pictures[0].place, Some(2));
    assert!(
        s.order_pictures(CasePicturesOrderRequest {
            id: c.id.clone(),
            pictures: vec!["p3".into(), "p3".into()]
        })
        .is_err()
    );

    // A changed file is never handed out.
    std::fs::write(&file, png(40, 30, 8)).unwrap();
    let got = s
        .picture_image(CasePictureIdRequest {
            id: c.id.clone(),
            picture: "p1".into(),
        })
        .unwrap();
    assert!(got.data.is_none() && got.problem.unwrap().contains("changed after it was taken"));
    std::fs::write(&file, &bytes).unwrap();

    // Exported and imported with their files; one whose file was changed is not kept.
    let mut bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    assert_eq!(bundle["version"], json!(4));
    assert_eq!(
        bundle["pictures"]["p1"],
        json!(crate::answers::base64(&bytes))
    );
    bundle["pictures"]["p3"] = json!(crate::answers::base64(&png(10, 10, 2)));
    let (_d2, other) = store();
    let imported = other.import(bundle).unwrap();
    let ids: Vec<_> = imported.pictures.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["p1", "p2"]);
    assert_eq!(imported.next_picture, 4, "numbers are never given again");
    let back = other
        .picture_image(CasePictureIdRequest {
            id: imported.id.clone(),
            picture: "p1".into(),
        })
        .unwrap();
    assert_eq!(
        back.data.as_deref(),
        Some(crate::answers::base64(&bytes).as_str())
    );
    let log = other
        .activity(CaseActivityRequest {
            id: imported.id.clone(),
            subject: None,
            limit: Some(5),
            skip: None,
            kind: None,
        })
        .unwrap();
    assert!(
        log.entries[0].text.contains("picture p3 was not kept"),
        "{}",
        log.entries[0].text
    );

    // Removing the trace takes its snips with it; the supplied picture stays.
    let c = s.remove_trace(&c.id, "t1").unwrap();
    let ids: Vec<_> = c.pictures.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["p2"]);
    assert!(!file.exists());
    assert!(kinds(&s, &c.id).contains(&ActivityKind::PictureRemoved));
    let c = s
        .remove_picture(CasePictureIdRequest {
            id: c.id.clone(),
            picture: "p2".into(),
        })
        .unwrap();
    assert!(c.pictures.is_empty() && c.version == 2);
    assert!(!s.dir().join(&c.id).join("pictures").join("p2.jpg").exists());
}
