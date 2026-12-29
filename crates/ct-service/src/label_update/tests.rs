//! Looks for new labels against a server on this computer, with label files signed by a test key.

use std::collections::HashMap;
use std::sync::Mutex;

use ct_labels::{BUILT_IN, UpdatePack};

use super::file::testing::{description, envelope, key, label_file, packed, public};
use super::*;
use crate::ServiceConfig;
use crate::views::LabelLookupRequest;

const ADDRESS: &str = "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2";
const HOUR: u64 = 3_600;

/// Serves files by name and remembers what was asked for.
struct Server {
    address: String,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    async fn start() -> Self {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/labels/", listener.local_addr().unwrap());
        let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let (served, noted) = (files.clone(), asked.clone());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf).await {
                        Ok(n) if n > 0 => request.extend_from_slice(&buf[..n]),
                        _ => break,
                    }
                }
                let text = String::from_utf8_lossy(&request).into_owned();
                let path = text.split(' ').nth(1).unwrap_or("");
                let name = path.strip_prefix("/labels/").unwrap_or(path).to_string();
                noted.lock().unwrap().push(name.clone());
                let body = served.lock().unwrap().get(&name).cloned();
                let (status, body) = match body {
                    Some(b) => ("200 OK", b),
                    None => ("404 Not Found", b"Not Found".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&body).await;
            }
        });
        Server {
            address,
            files,
            asked,
        }
    }

    /// Publishes a label file: its description and the file, in place of what was there.
    fn publish(&self, (description, name, data): (Vec<u8>, String, Vec<u8>)) {
        let mut files = self.files.lock().unwrap();
        files.clear();
        files.insert(DESCRIPTION.into(), description);
        files.insert(name, data);
    }

    /// What was asked for since the last time.
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    fn source(&self) -> LabelSource {
        LabelSource {
            address: self.address.clone(),
            keys: vec![public(&key(1))],
            direct: true,
        }
    }
}

/// When the labels of the build under test are of; a label file is newer than that.
fn built_in() -> u64 {
    built_in_of().unwrap()
}

/// The built-in packs, one of them saying something else and one more.
fn changed_packs(entity: &str) -> Vec<UpdatePack> {
    let mut packs: Vec<UpdatePack> = ct_labels::builtin_packs()
        .iter()
        .map(|(file, text)| UpdatePack {
            file: file.to_string(),
            text: text.to_string(),
        })
        .collect();
    let first = &mut packs[0];
    first.text = first.text.replacen("title = \"", "title = \"Changed: ", 1);
    packs.push(UpdatePack {
        file: "brand-new.toml".into(),
        text: format!(
            "[pack]\nid = \"brand-new\"\ntitle = \"t\"\nsource = \"https://example.org\"\n\
             licence = \"CC0\"\ncategory = \"exchange\"\nconfidence = \"high\"\n\n\
             [[group]]\nentity = \"{entity}\"\nbitcoin = [\"{ADDRESS}\"]\n"
        ),
    });
    packs
}

/// The label file most tests publish: those packs, packed once for all of them.
fn newer_labels(
    edition: u64,
    labels_of: u64,
    pair: &aws_lc_rs::signature::Ed25519KeyPair,
) -> (Vec<u8>, String, Vec<u8>) {
    static PACKED: std::sync::OnceLock<(usize, Vec<u8>)> = std::sync::OnceLock::new();
    let (packs, data) = PACKED.get_or_init(|| {
        let packs = changed_packs("Example Exchange");
        (packs.len(), packed(&packs))
    });
    let d = description(edition, labels_of, *packs, data);
    (
        envelope(&d.to_string(), &[pair]),
        file::file_name(edition),
        data.clone(),
    )
}

fn service(dir: &Path, source: LabelSource, looks_by_itself: bool) -> AppService {
    AppService::with_provider(
        Box::new(ct_trace::testing::MemoryBitcoin::new([])),
        ServiceConfig {
            label_source: Some(source),
            looks_by_itself,
            ..ServiceConfig::in_folder(dir)
        },
        None,
    )
    .unwrap()
}

/// Who the labels in use say the test's address belongs to.
fn named(s: &AppService) -> Vec<String> {
    s.label_lookup(LabelLookupRequest {
        address: ADDRESS.into(),
        chain: None,
    })
    .unwrap()
    .into_iter()
    .map(|l| l.entity)
    .collect()
}

fn outcome(v: &LabelUpdateView) -> (LabelLookOutcome, String) {
    let l = v.last_look.clone().unwrap();
    (l.outcome, l.detail.unwrap_or_default())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newer_label_file_is_fetched_checked_and_used_from_then_on() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let edition = built_in() + 10 * 86_400;
    server.publish(newer_labels(edition, built_in() + 60, &key(1)));
    let s = service(dir.path(), server.source(), false);
    let before = s.label_update_status();
    assert!(before.available && before.automatic && !before.by_itself && !before.to_say);
    assert_eq!(before.labels_of, Some(built_in()));
    assert_eq!(
        (before.in_use, before.last_look, before.next_look),
        (None, None, None)
    );
    assert!(named(&s).is_empty());
    let running = s.labels();

    let v = s.label_update_now().await.unwrap();
    assert_eq!(outcome(&v), (LabelLookOutcome::New, String::new()));
    let f = v.in_use.clone().unwrap();
    assert_eq!((f.edition, f.labels_of), (edition, built_in() + 60));
    assert_eq!(f.packs, ct_labels::builtin_packs().len() + 1);
    assert_eq!((f.changed, f.kept_built_in), (2, 0));
    assert_eq!(v.labels_of, Some(built_in() + 60));
    assert_eq!(named(&s), ["Example Exchange"]);
    assert_eq!(
        server.asked(),
        [DESCRIPTION.to_string(), file::file_name(edition)]
    );
    // A trace that was running keeps the labels it began with, and says which.
    assert!(running.file.is_none());
    assert!(s.label_data(&running).label_file.is_none());

    // What a trace records from now on: the file its packs come from, and which packs do.
    let data = s.label_data(&s.labels());
    let reference = data.label_file.unwrap();
    assert_eq!(
        (reference.labels_of, reference.commit.as_str()),
        (built_in() + 60, f.commit.as_str())
    );
    let origin = |id: &str| {
        data.packs
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.origin.as_str())
    };
    assert_eq!(origin("brand-new"), Some(FROM_LABEL_FILE));
    let changed = data.packs.iter().find(|p| p.title.starts_with("Changed: "));
    assert_eq!(changed.unwrap().origin, FROM_LABEL_FILE);
    assert_eq!(origin(ct_labels::ofac::OFAC_PACK_ID), Some(BUILT_IN));

    // Nothing newer: only the description is read again.
    let v = s.label_update_now().await.unwrap();
    assert_eq!(outcome(&v).0, LabelLookOutcome::NoNewer);
    assert_eq!(server.asked(), [DESCRIPTION]);

    // The next start uses it without asking anybody, and the person's own labels stay on top.
    std::fs::create_dir_all(dir.path().join("labels")).unwrap();
    std::fs::write(
        dir.path().join("labels/mine.toml"),
        changed_packs("Mine").pop().unwrap().text,
    )
    .unwrap();
    let again = service(dir.path(), server.source(), false);
    assert_eq!(again.label_update_status().in_use, Some(f));
    assert_eq!(named(&again), ["Mine"]);
    assert!(server.asked().is_empty());
}

/// Another window fetched it already: it is read from the folder they share.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_another_window_fetched_is_not_fetched_again() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let one = service(dir.path(), server.source(), false);
    let other = service(dir.path(), server.source(), false);
    server.publish(newer_labels(built_in() + HOUR, built_in(), &key(1)));
    one.label_update_now().await.unwrap();
    assert_eq!(server.asked().len(), 2);
    assert!(named(&other).is_empty());
    let v = other.label_update_now().await.unwrap();
    assert_eq!(outcome(&v).0, LabelLookOutcome::New);
    assert_eq!(named(&other), ["Example Exchange"]);
    assert_eq!(server.asked(), [DESCRIPTION]);
}

/// A look cut off halfway, as when the page that asked for it is closed, is no longer running.
#[tokio::test(flavor = "multi_thread")]
async fn a_look_cut_off_is_over() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let s = service(dir.path(), server.source(), false);
    server.publish(newer_labels(built_in() + HOUR, built_in(), &key(1)));
    let cut = tokio::time::timeout(std::time::Duration::ZERO, s.label_update_now()).await;
    assert!(cut.is_err());
    assert!(!s.label_update_status().looking);
    assert_eq!(
        outcome(&s.label_update_now().await.unwrap()).0,
        LabelLookOutcome::New
    );
}

/// Whatever is wrong with a label file, the labels in use stay, and the reason is said.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_does_not_pass_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let s = service(dir.path(), server.source(), false);
    let labels = s.labels().digest();
    let (edition, of) = (built_in() + HOUR, built_in());
    let good = || newer_labels(edition, of, &key(1));

    let other_key = newer_labels(edition, of, &key(2));
    // Another file of the same length, and a longer one.
    let mut other_file = good();
    *other_file.2.last_mut().unwrap() ^= 1;
    let mut longer = good();
    longer.2.push(0);
    let mut cut = good();
    cut.2.truncate(1_000);
    let mut few = changed_packs("Example Exchange");
    few.drain(..few.len() - 1);
    for (published, why) in [
        (other_key, "signature"),
        (other_file, "not the file"),
        (longer, "not read"),
        (cut, "not the file"),
        (label_file(&few, edition, of, &key(1)), "too few"),
        (
            (b"<html>".to_vec(), "x".to_string(), Vec::new()),
            "cannot be read",
        ),
    ] {
        server.publish(published);
        let v = s.label_update_now().await.unwrap();
        let (outcome, detail) = outcome(&v);
        assert_eq!(outcome, LabelLookOutcome::Failed, "{why}");
        assert!(detail.contains(why), "{detail}");
        assert_eq!(v.in_use, None);
        assert_eq!(s.labels().digest(), labels);
        assert!(
            !dir.path().join("label-update").join(DESCRIPTION).exists(),
            "{why}: kept"
        );
    }
    // Nothing published, and nobody there.
    server.files.lock().unwrap().clear();
    let v = s.label_update_now().await.unwrap();
    assert!(outcome(&v).1.contains("no file labels.json"), "{v:?}");
    let nobody = LabelSource {
        address: "http://127.0.0.1:9/".into(),
        ..server.source()
    };
    let s = service(&dir.path().join("second"), nobody, false);
    let v = s.label_update_now().await.unwrap();
    assert_eq!(outcome(&v).0, LabelLookOutcome::Failed);
    // The file after them is taken as if nothing had been.
    server.publish(good());
    let s = service(dir.path(), server.source(), false);
    let v = s.label_update_now().await.unwrap();
    assert_eq!(outcome(&v).0, LabelLookOutcome::New);
}

/// Never backwards: a file with labels older than the built-in ones is not fetched, and one kept
/// from before a newer version was installed is not used.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_older_than_the_built_in_labels_is_passed_over() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let (description, name, data) = newer_labels(built_in() + HOUR, built_in() - 1, &key(1));
    server.publish((description.clone(), name.clone(), data.clone()));
    let s = service(dir.path(), server.source(), false);
    let v = s.label_update_now().await.unwrap();
    assert_eq!(outcome(&v).0, LabelLookOutcome::NoNewer);
    assert_eq!(server.asked(), [DESCRIPTION]);

    let kept = Kept {
        folder: Some(dir.path().join("label-update")),
    };
    kept.store(&description, &name, &data).unwrap();
    let s = service(dir.path(), server.source(), false);
    assert_eq!(s.label_update_status().in_use, None);
    assert!(named(&s).is_empty());
}

/// A later format: said as such, the labels stay, and the version to install is named.
#[tokio::test(flavor = "multi_thread")]
async fn a_format_of_a_later_version_names_the_version_that_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let s = service(dir.path(), server.source(), false);
    let publish = |format: u32, version: &str| {
        let data = packed(&[]);
        let mut d = description(built_in() + HOUR, built_in(), 0, &data);
        d["format"] = format.into();
        d["app"] = serde_json::json!({"version": version, "published": "2027-01-10"});
        server.publish((
            envelope(&d.to_string(), &[&key(1)]),
            "unused".into(),
            Vec::new(),
        ));
    };
    publish(2, "99.1.0");
    let v = s.label_update_now().await.unwrap();
    assert_eq!(outcome(&v).0, LabelLookOutcome::NeedsNewerVersion);
    let newer = v.newer_version.unwrap();
    assert_eq!(
        (newer.version.as_str(), newer.published.as_deref()),
        ("99.1.0", Some("2027-01-10"))
    );
    assert_eq!(newer.page, update::RELEASES_PAGE);
    assert_eq!(v.in_use, None);
    // The version running is not a newer one.
    publish(2, env!("CARGO_PKG_VERSION"));
    let v = s.label_update_now().await.unwrap();
    assert_eq!(v.newer_version, None);
}

/// What was kept is damaged: the built-in labels are used, Settings says why, and the next look
/// fetches the file afresh. Saying so again at every start would put that look off for ever.
#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_file_is_not_used_and_fetched_again() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let edition = built_in() + HOUR;
    server.publish(newer_labels(edition, built_in(), &key(1)));
    let s = service(dir.path(), server.source(), true);
    s.label_update_now().await.unwrap();
    server.asked();
    let file = dir
        .path()
        .join("label-update")
        .join(file::file_name(edition));
    std::fs::write(&file, "damaged").unwrap();

    let s = service(dir.path(), server.source(), true);
    let v = s.label_update_status();
    assert_eq!(v.in_use, None);
    assert!(named(&s).is_empty());
    let (what, why) = outcome(&v);
    assert_eq!(what, LabelLookOutcome::Failed);
    assert!(why.contains("cannot be used"), "{why}");
    let said = v.last_look.unwrap().at;
    assert_eq!(v.next_look, Some(said + 6 * HOUR));
    // Started again later: the same failure, not a new one.
    s.label_updates
        .kept
        .remember(|s| s.last_look.as_mut().unwrap().at = said - 5 * HOUR)
        .unwrap();
    let s = service(dir.path(), server.source(), true);
    assert_eq!(s.label_update_status().next_look, Some(said + HOUR));

    let v = s.label_update_now().await.unwrap();
    assert_eq!(outcome(&v).0, LabelLookOutcome::New);
    assert_eq!(server.asked().len(), 2);
    assert_eq!(named(&s), ["Example Exchange"]);
}

/// The desktop app looks by itself: not in the first hour, then once a week, and not at all once
/// it is switched off. The start page says so until the first look, or an answer.
#[tokio::test(flavor = "multi_thread")]
async fn the_weekly_look_waits_an_hour_and_can_be_switched_off() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let s = service(dir.path(), server.source(), true);
    let v = s.label_update_status();
    assert!(v.by_itself && v.automatic && v.to_say, "{v:?}");
    let first = s.label_updates.kept.state().first_start.unwrap();
    assert_eq!(v.next_look, Some(first + HOUR));
    s.label_update_if_due().await.unwrap();
    assert!(server.asked().is_empty(), "asked in the first hour");

    // The first start stays the first one, and the hour passes.
    let an_hour_ago = |s: &AppService| {
        s.label_updates
            .kept
            .remember(|s| s.first_start = Some(first - HOUR))
            .unwrap();
    };
    an_hour_ago(&s);
    let s = service(dir.path(), server.source(), true);
    assert_eq!(s.label_updates.kept.state().first_start, Some(first - HOUR));
    // Switched off before it looked: nothing goes out, now or later, and nothing is said.
    let off = s
        .settings_label_updates(SetLabelUpdatesRequest { automatic: false })
        .unwrap();
    assert!(!off.automatic && !off.to_say);
    assert_eq!(off.next_look, None);
    s.label_update_if_due().await.unwrap();
    assert!(server.asked().is_empty(), "asked while switched off");
    assert!(
        !service(dir.path(), server.source(), true)
            .label_update_status()
            .automatic
    );
    // On again: due, and then once a week. It failed (nothing is published): six hours.
    s.settings_label_updates(SetLabelUpdatesRequest { automatic: true })
        .unwrap();
    s.label_update_if_due().await.unwrap();
    assert_eq!(server.asked(), [DESCRIPTION]);
    s.label_update_if_due().await.unwrap();
    assert!(server.asked().is_empty(), "asked again at once");
    let v = s.label_update_status();
    assert_eq!(v.next_look, Some(v.last_look.unwrap().at + 6 * HOUR));
    assert!(!v.to_say);

    // Settings that cannot be read may say it is off.
    std::fs::write(dir.path().join("settings.json"), "{\"label_updates\":").unwrap();
    let v = s.label_update_status();
    assert!(!v.automatic && v.next_look.is_none());
}

/// Pressing the button answers the start page's line as well as the switch does.
#[tokio::test(flavor = "multi_thread")]
async fn the_start_page_says_it_until_the_first_look() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    let s = service(dir.path(), server.source(), true);
    assert!(s.label_update_status().to_say);
    assert!(!s.label_update_now().await.unwrap().to_say);
    // `chaintrail serve` never looks by itself, so it has nothing to say.
    let served = service(&dir.path().join("served"), server.source(), false);
    let v = served.label_update_status();
    assert!(!v.to_say && v.next_look.is_none());
}

/// A build without a key asks for nothing, whoever presses what.
#[tokio::test(flavor = "multi_thread")]
async fn a_build_without_a_key_sends_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start().await;
    server.publish(newer_labels(built_in() + HOUR, built_in(), &key(1)));
    let keyless = LabelSource {
        keys: Vec::new(),
        ..server.source()
    };
    let s = service(dir.path(), keyless, true);
    let v = s.label_update_now().await.unwrap();
    assert!(!v.available && !v.to_say && v.next_look.is_none() && v.in_use.is_none());
    s.label_update_if_due().await.unwrap();
    assert!(server.asked().is_empty());
    assert!(!dir.path().join("label-update").exists());
}

/// The two files brought to a computer by hand are read from the folder given, with the same
/// checks, and nobody is asked.
#[tokio::test(flavor = "multi_thread")]
async fn a_label_file_is_taken_from_a_folder() {
    let (dir, brought) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let server = Server::start().await;
    let updates = LabelUpdates::open(
        Some(dir.path().join("label-update")),
        server.source(),
        false,
    );
    let look = updates.look(Some(brought.path())).await;
    assert!(look.detail.unwrap().contains("no file labels.json"));
    let (description, name, data) = newer_labels(built_in() + HOUR, built_in(), &key(1));
    std::fs::write(brought.path().join(DESCRIPTION), description).unwrap();
    let look = updates.look(Some(brought.path())).await;
    assert!(look.detail.unwrap().contains(&name));
    std::fs::write(brought.path().join(&name), data).unwrap();
    assert_eq!(
        updates.look(Some(brought.path())).await.outcome,
        LabelLookOutcome::New
    );
    assert!(updates.in_use().is_some());
    assert!(server.asked().is_empty());
}

/// A file as the publishing job makes and signs it: `tools/publish_labels.py`, whose tests made this
/// one (`CT_WRITE_LABEL_FIXTURE=1`) and hold it to what the tool makes today.
#[tokio::test]
async fn a_file_of_the_publishing_job_is_read() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/label_file");
    let key = std::fs::read_to_string(folder.join("key.txt")).unwrap();
    let key = public_key(key.trim()).unwrap();
    let read = check_label_file(&folder, &[key]).await.unwrap();
    assert_eq!(
        read,
        CheckedLabelFile {
            labels_of: 1_798_070_400,
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            packs: 1,
            labels: 1,
            changed: 1,
            kept_built_in: 0,
        }
    );
    let e = check_label_file(&folder, &[[7; 32]]).await.unwrap_err();
    assert!(e.contains("signature"), "{e}");
}

/// The keys compiled in are keys, each 64 hex digits, and the address is a folder of this
/// project's releases page.
#[test]
fn the_built_in_source_is_sound() {
    let own = LabelSource::default();
    assert_eq!(own.keys.len(), PUBLIC_KEYS.len());
    assert!(own.address.starts_with(update::RELEASES_PAGE) && own.address.ends_with('/'));
    assert!(!own.direct);
    assert!(built_in() > 1_798_000_000);
}
