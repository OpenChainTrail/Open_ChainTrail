//! The keychain of the system the test runs on (ADR-0172), written, read and emptied for real. Ignored
//! by itself: it needs a keychain that opens without a question. The build machines run it on
//! Windows, macOS and Linux (`ci.yml`, `macos.yml`); on Linux by hand:
//! `dbus-run-session -- bash tools/with_keyring.sh cargo test -p ct-service --test system_keychain -- --ignored`

use ct_service::keychain;
use ct_service::settings::SettingsStore;

#[test]
#[ignore = "writes to this computer's keychain"]
fn keys_go_into_this_systems_keychain_and_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let open = || SettingsStore::with_keychain(Some(path.clone()), keychain::system());
    // Made-up keys as an earlier version saved them, as long as any the app takes.
    let long = "f".repeat(200);
    let old = format!(r#"{{"alchemy_key":"made-up-alchemy","fastnear_key":"{long}"}}"#);
    std::fs::write(&path, old).unwrap();
    let store = open();
    store.move_keys().unwrap();
    let kept = store.keys_kept();
    assert!(kept.in_keychain, "{:?}", kept.problem);
    let file = std::fs::read_to_string(&path).unwrap();
    assert!(!file.contains("made-up") && !file.contains(&long), "{file}");
    // Another start reads them from the keychain; one is changed, then all are removed.
    let store = open();
    assert_eq!(store.load().fastnear_key.as_deref(), Some(long.as_str()));
    store
        .update(|s| s.alchemy_key = Some("made-up-second".into()))
        .unwrap();
    assert_eq!(open().load().alchemy_key.as_deref(), Some("made-up-second"));
    store
        .update(|s| {
            s.alchemy_key = None;
            s.fastnear_key = None;
        })
        .unwrap();
    let store = open();
    assert!(store.load().alchemy_key.is_none() && store.keys_kept().problem.is_none());
}
