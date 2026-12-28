//! Imports read straight into their typed parts, every string checked as typed text is, and
//! pictures without the details a camera or phone hides in them (ADR-0090).

use super::*;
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

/// Every trace among the UI's fixtures, as the board would save it.
fn fixture_traces() -> Vec<(String, TraceKind, Value, Value)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/ui/fixtures");
    let mut out = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    for path in names {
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
        out.push((name, kind, request, view));
    }
    assert!(out.len() >= 10, "{} fixtures", out.len());
    out
}

fn add(s: &CaseStore, id: &str, kind: TraceKind, request: &Value, view: &Value) -> CaseFile {
    s.add_trace(CaseAddTraceRequest {
        id: id.into(),
        kind,
        request: request.clone(),
        view: view.clone(),
        view_state: Some(json!({ "lead": 0, "ws": { "marks": [{ "text": "می\u{200C}خواهم" }] } })),
        title: None,
        note: None,
    })
    .unwrap()
}

/// A case with one trace (the first fixture), exported.
fn one_trace_export() -> Value {
    let (_d, s) = store();
    let c = create(&s, "One trace");
    let (_, kind, request, view) = fixture_traces().remove(0);
    add(&s, &c.id, kind, &request, &view);
    serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap()
}

/// The request as the app sends it: the file's text in one JSON string.
fn as_sent(bundle: &Value) -> ImportText {
    let body = json!({ "bundle": bundle.to_string() }).to_string();
    let req: CaseImportRequest = serde_json::from_str(&body).unwrap();
    ImportText::from_request(req.bundle).unwrap()
}

#[test]
fn every_fixture_trace_travels_through_an_export_as_text_or_as_json() {
    let (_d, s) = store();
    let c = create(&s, "Fixtures");
    let traces = fixture_traces();
    for (_, kind, request, view) in &traces {
        add(&s, &c.id, *kind, request, view);
    }
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    let (_d2, other) = store();
    // The file's text in a string (what the app sends), or its JSON itself (older callers).
    let body = json!({ "bundle": bundle.clone() }).to_string();
    let as_json: CaseImportRequest = serde_json::from_str(&body).unwrap();
    for text in [
        as_sent(&bundle),
        ImportText::from_request(as_json.bundle).unwrap(),
    ] {
        let imported = other.import(text).unwrap();
        assert_eq!(imported.traces.len(), traces.len());
        for (i, (name, _, request, view)) in traces.iter().enumerate() {
            let t = other.trace(&imported.id, &format!("t{}", i + 1)).unwrap();
            assert_eq!(&t.view, view, "{name}");
            assert_eq!(&t.request, request, "{name}");
            assert!(t.entry.imported);
            // The person's marks, in a script that needs its invisible joiner, come along.
            assert_eq!(
                t.view_state.unwrap()["ws"]["marks"][0]["text"],
                "می\u{200C}خواهم"
            );
        }
    }
}

#[test]
fn the_desktop_shell_s_arguments_give_the_file_s_text() {
    // The desktop shell decodes a command's arguments from a JSON value, not from text: the
    // file's text in a string comes through as it was, and so does its JSON.
    let (_d, s) = store();
    let c = create(&s, "Shell");
    let (_, kind, request, view) = fixture_traces().remove(0);
    add(&s, &c.id, kind, &request, &view);
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    for arg in [
        json!({ "bundle": bundle.to_string() }),
        json!({ "bundle": bundle.clone() }),
    ] {
        let req: CaseImportRequest = serde_json::from_value(arg).unwrap();
        let (_d2, other) = store();
        let imported = other
            .import(ImportText::from_request(req.bundle).unwrap())
            .unwrap();
        assert_eq!(other.trace(&imported.id, "t1").unwrap().view, view);
    }
}

/// A case file with a few values wrong (ADR-0118) is refused in words or taken, never a panic;
/// one taken can be opened and exported again. `CT_DAMAGE_ROUNDS` searches longer.
#[tokio::test]
async fn damaged_case_files_are_refused_or_taken_never_a_fault() {
    use ct_providers::damage::{Dice, damaged, rounds, survives};
    let mut files = Vec::new();
    for (_, kind, request, view) in fixture_traces() {
        if view.to_string().len() > 400_000 {
            continue;
        }
        let (_d, s) = store();
        let c = create(&s, "One trace");
        add(&s, &c.id, kind, &request, &view);
        files.push(serde_json::to_string(&s.export(&c.id, false).unwrap()).unwrap());
    }
    assert!(files.len() >= 5);
    let (_d, s) = store();
    survives(rounds(300), async |seed| {
        let mut dice = Dice::new(seed);
        let text = damaged(dice.pick(&files).unwrap(), &mut dice);
        let body = json!({ "bundle": text }).to_string();
        let Ok(req) = serde_json::from_str::<CaseImportRequest>(&body) else {
            return;
        };
        let Ok(case) = ImportText::from_request(req.bundle).and_then(|t| s.import(t)) else {
            return;
        };
        for t in &case.traces {
            let _ = s.trace(&case.id, &t.id);
        }
        let _ = s.export(&case.id, false);
        s.delete(&case.id).unwrap();
    })
    .await;
}

#[test]
fn a_file_that_is_not_a_case_export_says_so_first() {
    let (_d, s) = store();
    let e = s.import("this is not JSON").unwrap_err();
    assert!(e.message.contains("it is not JSON"), "{}", e.message);
    // A long list of numbers is not a case: refused before it is read into anything.
    let zeros = format!("[{}0]", "0,".repeat(200_000));
    let e = s.import(zeros.as_str()).unwrap_err();
    assert!(
        e.message.contains("not an OpenChainTrail case export file"),
        "{}",
        e.message
    );
    let e = s
        .import(json!({ "format": "chaintrail-case-export", "version": 99 }))
        .unwrap_err();
    assert!(e.message.contains("newer version"), "{}", e.message);
    let e = s
        .import(json!({ "format": "chaintrail-case-export", "version": 4 }))
        .unwrap_err();
    assert!(e.message.contains("damaged"), "{}", e.message);
    assert!(s.list().cases.is_empty());
}

/// A label "Coin" + RLO + "esab" + PDF is shown as "Coinbase": every
/// string of an imported trace is checked as typed text is, and the import is refused in words.
#[test]
fn a_label_that_reads_as_another_name_is_refused_on_import() {
    let bundle = one_trace_export();
    let (_d, s) = store();
    // How the file is changed, the part named, and what the refusal says.
    type Tamper = (fn(&mut Value), &'static str, &'static str);
    let cases: [Tamper; 4] = [
        (
            |b| {
                b["traces"][0]["view"]["graph"]["nodes"][0]["label"] =
                    json!("Coin\u{202E}esab\u{202C}")
            },
            "text-direction character (a right-to-left override, U+202E)",
            "at graph.nodes[0].label",
        ),
        (
            |b| b["traces"][0]["view"]["report"]["leads"][0]["title"] = json!("Bin\u{200B}ance"),
            "invisible character (a zero-width space, U+200B)",
            "at report.leads[0].title",
        ),
        (
            |b| b["traces"][0]["request"]["note"] = json!("a\u{2066}b"),
            "the request of its trace t1",
            "U+2066",
        ),
        (
            |b| b["traces"][0]["view_state"]["ws"]["marks"][0]["text"] = json!("x\u{202E}y"),
            "the screen state of its trace t1",
            "U+202E",
        ),
    ];
    for (change, said, at) in cases {
        let mut b = bundle.clone();
        change(&mut b);
        for text in [ImportText::from(b.clone()), as_sent(&b)] {
            let e = s.import(text).unwrap_err();
            assert!(
                e.message.starts_with("This case file was not imported"),
                "{}",
                e.message
            );
            assert!(
                e.message.contains(said) && e.message.contains(at),
                "{}",
                e.message
            );
            assert!(
                !e.message.contains(['\u{202E}', '\u{200B}', '\u{2066}']),
                "{}",
                e.message
            );
        }
    }
    assert!(s.list().cases.is_empty(), "nothing imported");

    // A token's own symbol is the chain's text, kept as the trace read it.
    let mut b = bundle;
    let view = &mut b["traces"][0]["view"];
    let at = if view["report"]["seed_asset"].is_object() {
        &mut view["report"]["seed_asset"]["symbol"]
    } else {
        view["graph"]["edges"][0]["asset"] = json!({ "symbol": "x" });
        &mut view["graph"]["edges"][0]["asset"]["symbol"]
    };
    *at = json!("\u{202E}USDT");
    s.import(b).unwrap();
}

#[test]
fn the_case_s_own_text_is_checked_as_typed() {
    let bundle = one_trace_export();
    let (_d, s) = store();
    for (field, text) in [("title", "Case \u{202E}x"), ("notes", "notes \u{2067}x")] {
        let mut b = bundle.clone();
        b["case"][field] = json!(text);
        let e = s.import(b).unwrap_err();
        assert!(
            e.message.contains("text-direction character"),
            "{field}: {}",
            e.message
        );
    }
    // A person's notes may need the invisible joiners of their script.
    let mut b = bundle;
    b["case"]["notes"] = json!("می\u{200C}خواهم");
    assert_eq!(s.import(b).unwrap().notes, "می\u{200C}خواهم");
}

// ---- Pictures ---------------------------------------------------------------------------

fn picture_fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/pictures")
            .join(name),
    )
    .unwrap()
}

fn supplied(case: &str, bytes: &[u8], keep_details: bool) -> CasePictureAddRequest {
    CasePictureAddRequest {
        id: case.into(),
        kind: PictureKind::Supplied,
        trace: None,
        view: None,
        lead: None,
        follow: None,
        points: vec![],
        shows: String::new(),
        words: "The exchange's reply".into(),
        taken_at: None,
        data: crate::answers::base64(bytes),
        keep_details,
    }
}

fn sha(b: &[u8]) -> String {
    ct_providers::requests::sha256_hex(b)
}

/// The newest entry of the case's activity log.
fn last_log(s: &CaseStore, id: &str) -> String {
    s.activity(CaseActivityRequest {
        id: id.into(),
        subject: None,
        limit: Some(1),
        skip: None,
        kind: None,
    })
    .unwrap()
    .entries[0]
        .text
        .clone()
}

/// A phone's photo holds a GPS position, the camera and a name, which would be in every
/// report: they are taken out when it is added, the fingerprint is of the
/// file as kept, and the file as added keeps its own beside it.
#[test]
fn a_phone_s_picture_is_kept_without_its_hidden_details() {
    let (_d, s) = store();
    let c = create(&s, "Pictures");
    let phone = picture_fixture("phone.jpg");
    let clean = picture_fixture("phone.clean.jpg");
    let c = s.add_picture(supplied(&c.id, &phone, false)).unwrap();
    let p = &c.pictures[0];
    assert_eq!(p.sha256, sha(&clean));
    assert_eq!(p.bytes, clean.len() as u64);
    assert_eq!((p.width, p.height), (64, 48));
    let h = p.hidden.as_ref().unwrap();
    assert_eq!(
        h.found,
        [
            HiddenKind::Location,
            HiddenKind::Camera,
            HiddenKind::Author,
            HiddenKind::Other
        ]
    );
    assert!(!h.kept);
    assert_eq!(h.added_sha256.as_deref(), Some(sha(&phone).as_str()));
    let file = std::fs::read(s.dir().join(&c.id).join("pictures/p1.jpg")).unwrap();
    assert!(file == clean);
    let image = s
        .picture_image(CasePictureIdRequest {
            id: c.id.clone(),
            picture: "p1".into(),
        })
        .unwrap();
    assert_eq!(image.data, Some(crate::answers::base64(&clean)));
    let log = last_log(&s, &c.id);
    assert!(
        log.contains("the details its file hid (where it was taken, the camera or phone, a name and other details) were taken out")
            && log.contains(&sha(&phone)),
        "{log}"
    );

    // Kept as it is only when the person chooses so.
    let c = s.add_picture(supplied(&c.id, &phone, true)).unwrap();
    let p = &c.pictures[1];
    assert_eq!(p.sha256, sha(&phone));
    assert!(p.hidden.as_ref().unwrap().kept);
    assert!(last_log(&s, &c.id).contains("kept with the details its file hides"));

    // A picture with none is kept as it is, with no record of them.
    let plain = picture_fixture("plain.png");
    let c = s.add_picture(supplied(&c.id, &plain, false)).unwrap();
    assert_eq!(c.pictures[2].sha256, sha(&plain));
    assert_eq!(c.pictures[2].hidden, None);
    let json = serde_json::to_string(&c.pictures[2]).unwrap();
    assert!(!json.contains("hidden"), "{json}");
}

#[test]
fn an_imported_picture_is_cleaned_unless_its_record_says_they_were_kept_by_choice() {
    let (_d, s) = store();
    let c = create(&s, "Pictures");
    let phone = picture_fixture("phone.jpg");
    let clean = picture_fixture("phone.clean.jpg");
    s.add_picture(supplied(&c.id, &phone, false)).unwrap();
    s.add_picture(supplied(&c.id, &phone, true)).unwrap();
    let bundle = serde_json::to_value(s.export(&c.id, false).unwrap()).unwrap();
    assert_eq!(
        bundle["pictures"]["p1"],
        json!(crate::answers::base64(&clean)),
        "the export carries the file as kept"
    );

    // As exported: the first as kept, its record with it; the second as chosen.
    let (_d2, other) = store();
    let imported = other.import(bundle.clone()).unwrap();
    assert_eq!(imported.pictures[0], s.get(&c.id).unwrap().pictures[0]);
    assert_eq!(imported.pictures[1].sha256, sha(&phone));
    assert!(imported.pictures[1].hidden.as_ref().unwrap().kept);
    assert!(!last_log(&other, &imported.id).contains("taken out"));

    // A file that carries them without saying it chose to (an older ChainTrail's): taken out
    // here, and the import says so.
    let mut older = bundle;
    older["case"]["pictures"][1]
        .as_object_mut()
        .unwrap()
        .remove("hidden");
    let imported = other.import(older).unwrap();
    let p = &imported.pictures[1];
    assert_eq!(p.sha256, sha(&clean));
    let h = p.hidden.as_ref().unwrap();
    assert!(!h.kept);
    assert_eq!(h.added_sha256.as_deref(), Some(sha(&phone).as_str()));
    let file = std::fs::read(other.dir().join(&imported.id).join("pictures/p2.jpg")).unwrap();
    assert!(file == clean);
    let log = last_log(&other, &imported.id);
    assert!(log.contains("taken out of picture p2"), "{log}");
}

/// Megabytes in a field no trace has are refused in words, at any depth; a large real trace and
/// a small unknown field, as another version may write, are not.
#[test]
fn a_trace_that_carries_megabytes_of_something_else_is_refused() {
    let bundle = one_trace_export();
    let try_with = |change: &dyn Fn(&mut Value)| {
        let mut b = bundle.clone();
        change(&mut b);
        let (_d, s) = store();
        let r = s.import(as_sent(&b)).map(|_| ()).map_err(|e| e.message);
        (r, s.list().cases.len())
    };
    let junk = || json!("x".repeat(6 * 1024 * 1024));
    let deep: [&dyn Fn(&mut Value); 3] = [
        &|b| b["traces"][0]["view"]["filler"] = junk(),
        &|b| b["traces"][0]["view"]["report"]["filler"] = json!([junk()]),
        &|b| b["traces"][0]["request"]["filler"] = junk(),
    ];
    for change in deep {
        let (r, kept) = try_with(change);
        let e = r.unwrap_err();
        assert!(e.contains("unusually large"), "{e}");
        assert!(e.contains("its trace t1"), "{e}");
        assert_eq!(kept, 0);
    }
    // The case's own list repeats each request: it is held to the same limit.
    let (r, kept) = try_with(&|b| b["case"]["traces"][0]["request"]["filler"] = junk());
    let e = r.unwrap_err();
    assert!(e.contains("its list of traces carries"), "{e}");
    assert_eq!(kept, 0);
    let (r, _) = try_with(&|b| b["traces"][0]["view"]["newer"] = json!("x".repeat(1000)));
    assert_eq!(r, Ok(()));
}
