//! The commands on in-memory sources, one file per kind of command.

mod accounts;
mod batches;
mod company_key;
mod deposit_code;
mod kept_check;
mod label_commands;
mod queries;
mod recall;
mod same_key;
mod several;
mod swap_vault;
mod watch;
mod whose;

use super::*;
use ct_core::LabelLookup;

/// A saved proxy that cannot be used, or settings that cannot be read, never mean
/// "connect directly" (audit SEC-2, ER-1).
#[test]
fn a_proxy_that_cannot_be_used_is_an_error_at_start_never_no_proxy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = settings::SettingsStore::new(Some(path.clone()));
    // No settings yet, and settings without a proxy: direct, as asked.
    assert_eq!(startup_proxy(&store), Ok(None));
    std::fs::write(&path, r#"{"alchemy_key":"k"}"#).unwrap();
    assert_eq!(startup_proxy(&store), Ok(None));
    std::fs::write(&path, r#"{"proxy":"socks5h://127.0.0.1:9050"}"#).unwrap();
    assert_eq!(
        startup_proxy(&store),
        Ok(Some("socks5h://127.0.0.1:9050".into()))
    );
    // No port: not a proxy address.
    std::fs::write(&path, r#"{"proxy":"socks5h://me:secret@127.0.0.1"}"#).unwrap();
    let e = startup_proxy(&store).unwrap_err();
    assert!(e.contains("cannot be used") && e.contains("port"), "{e}");
    assert!(!e.contains("secret"), "{e}");
    // Settings that cannot be read may hold a proxy.
    std::fs::write(&path, r#"{"proxy":"socks5h://127.0.0.1:9050""#).unwrap();
    let e = startup_proxy(&store).unwrap_err();
    assert!(e.contains("settings.json"), "{e}");
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("ct-service-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Where things are kept is shown without the name of the person's account: a screenshot of the
/// Cases page gave it away. Run in a process of its own, whose home folder is a test folder.
#[test]
fn folders_are_shown_without_the_home_folder() {
    const NAME: &str = "tests::folders_are_shown_without_the_home_folder";
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    if std::env::var_os("CT_TEST_HOME").is_none() {
        let home = temp_dir("someone");
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--nocapture"])
            .env(variable, &home)
            .env("CT_TEST_HOME", "1")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && text.contains("1 passed"), "{text}");
        std::fs::remove_dir_all(&home).unwrap();
        return;
    }
    let home = std::path::PathBuf::from(std::env::var_os(variable).unwrap());
    let data = home.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let s = AppService::with_provider(
        Box::new(ct_trace::testing::MemoryBitcoin::new([])),
        ServiceConfig::in_folder(&data),
        Some(data.join("cache.sqlite")),
    )
    .unwrap();
    let status = s.status();
    let cases = s.case_list().unwrap();
    let forgotten = s.data_forget().unwrap();
    let shown = [
        status.cache.clone(),
        status.user_labels_dir.clone(),
        Some(cases.folder.clone()),
        forgotten.cases_folder.clone(),
    ];
    let sign = if cfg!(windows) { "%USERPROFILE%" } else { "~" };
    for folder in shown {
        assert!(
            folder.as_ref().is_some_and(|f| f.starts_with(sign)),
            "{folder:?}"
        );
    }
    for view in [
        serde_json::to_string(&status).unwrap(),
        serde_json::to_string(&cases).unwrap(),
        serde_json::to_string(&forgotten).unwrap(),
    ] {
        assert!(!view.contains("someone"), "{view}");
    }
}

/// `ServiceConfig::in_folder` keeps the user's labels in its folder: a pack there is read
/// (a broken one reported), a label added is written there, and nothing of the app's own
/// data folder is read (audit TEST-14).
#[test]
fn a_folder_config_reads_and_writes_the_users_labels_there() {
    let dir = temp_dir("labels-folder");
    std::fs::create_dir_all(dir.join("labels")).unwrap();
    std::fs::write(dir.join("labels/broken.toml"), "not a pack").unwrap();
    let s = AppService::with_provider(
        Box::new(ct_trace::testing::MemoryBitcoin::new([])),
        ServiceConfig::in_folder(&dir),
        None,
    )
    .unwrap();
    let status = s.status();
    assert_eq!(status.user_labels_dir, Some(home_path(&dir.join("labels"))));
    assert!(
        status.warnings.iter().any(|w| w.contains("broken.toml")),
        "{:?}",
        status.warnings
    );
    s.label_add(AddLabelRequest {
        address: "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa".into(),
        chain: None,
        entity: "Mine".into(),
        category: ct_core::EntityCategory::Exchange,
        confidence: ct_core::Confidence::Low,
        note: None,
        source: None,
    })
    .unwrap();
    let written: Vec<_> = std::fs::read_dir(dir.join("labels"))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "broken.toml" && n.ends_with(".toml"))
        .collect();
    assert_eq!(written.len(), 1, "{written:?}");
}

#[test]
fn damaged_cache_is_moved_aside_but_a_newer_one_is_kept() {
    let dir = temp_dir("cache");
    // Damaged: moved aside, a new cache started.
    let bad = dir.join("bad.sqlite");
    std::fs::write(&bad, b"this is not a database at all, just text....").unwrap();
    let mut warnings = Vec::new();
    assert!(open_cache(&bad, &mut warnings).is_some());
    assert!(warnings[0].contains("damaged"), "{warnings:?}");
    assert!(
        std::fs::read_dir(&dir).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains("broken-"))
    );
    // Written by a newer version (schema 999): left in place, run without a cache.
    let newer = dir.join("newer.sqlite");
    drop(ct_store::Store::open(&newer).unwrap());
    let mut bytes = std::fs::read(&newer).unwrap();
    bytes[60..64].copy_from_slice(&999u32.to_be_bytes());
    std::fs::write(&newer, &bytes).unwrap();
    let mut warnings = Vec::new();
    assert!(open_cache(&newer, &mut warnings).is_none());
    assert!(warnings[0].contains("newer version"), "{warnings:?}");
    assert_eq!(std::fs::read(&newer).unwrap(), bytes);
    let _ = std::fs::remove_dir_all(&dir);
}

use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};

fn service() -> AppService {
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
    AppService::with_provider(
        Box::new(MemoryBitcoin::new([t1, t2])),
        ServiceConfig::in_folder(&temp_dir("service")),
        None,
    )
    .unwrap()
}
