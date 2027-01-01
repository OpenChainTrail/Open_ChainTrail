//! The user's settings, kept on this computer (`settings.json` in the app's data folder): the
//! Alchemy key Ethereum is read with and the Infura key its facts are verified with
//! (ADR-0023), and the optional TronGrid key that raises its limits
//! (ADR-0020), and FastNEAR's, which does the same for NEAR's ledger (ADR-0125). A key is never
//! sent to the UI or written to a log; on Linux and macOS the file is readable by its owner only.
//! Beside them the switch of the weekly label update (ADR-0130).
//!
//! The keys themselves are in the operating system's keychain (ADR-0172, `keychain.rs`). The file
//! holds a key only where the keychain could not take it; such a key is the newer one, and moves
//! into the keychain as soon as that opens. Keys an earlier version saved move the same way.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::{Result, ServiceError};
use crate::keychain::{KeyRing, Keychain, KeychainError, LONG_WAIT};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    /// Alchemy's key: where Ethereum is read from (ADR-0023).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alchemy_key: Option<String>,
    /// Infura's key: Ethereum's second source in "Verify facts" (ADR-0023).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infura_key: Option<String>,
    /// TronGrid's key (optional): sent to api.trongrid.io in a header (ADR-0020).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trongrid_key: Option<String>,
    /// FastNEAR's key (optional): sent to its hosts in a header (ADR-0125).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fastnear_key: Option<String>,
    /// Blockscout's key (optional): what Ethereum is read from while Alchemy does not answer,
    /// sent in a header (ADR-0193).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blockscout_key: Option<String>,
    /// The proxy every request goes through (http, https or socks5h, the last for
    /// Tor); applies when the app starts. It may hold a password, so it is shown without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    /// Look for new labels once a week without being asked (ADR-0130); on unless switched off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_updates: Option<bool>,
    /// The keys are in the keychain, written there at this moment (nanoseconds): another window
    /// reads them again when it changes. Absent while the keychain holds none of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys_in_keychain: Option<u64>,
}

impl Settings {
    fn keys_mut(&mut self) -> [&mut Option<String>; 5] {
        [
            &mut self.alchemy_key,
            &mut self.infura_key,
            &mut self.trongrid_key,
            &mut self.fastnear_key,
            &mut self.blockscout_key,
        ]
    }

    fn keys(&self) -> [&Option<String>; 5] {
        [
            &self.alchemy_key,
            &self.infura_key,
            &self.trongrid_key,
            &self.fastnear_key,
            &self.blockscout_key,
        ]
    }

    pub(crate) fn has_keys(&self) -> bool {
        self.keys().iter().any(|k| k.is_some())
    }

    /// The keys alone, which is what the keychain keeps.
    pub(crate) fn only_keys(&self) -> Settings {
        Settings {
            proxy: None,
            label_updates: None,
            keys_in_keychain: None,
            ..self.clone()
        }
    }

    /// These settings, with the keys of `newer` in place of their own where it has them.
    fn with_keys_of(mut self, newer: &Settings) -> Settings {
        for (mine, theirs) in self.keys_mut().into_iter().zip(newer.keys()) {
            if theirs.is_some() {
                mine.clone_from(theirs);
            }
        }
        self
    }

    /// These settings' keys beside everything else `other` says.
    fn beside(self, other: &Settings) -> Settings {
        let mut s = other.clone();
        for (to, from) in s.keys_mut().into_iter().zip(self.keys()) {
            to.clone_from(from);
        }
        s
    }
}

/// Where the saved keys are, and what keeps them from being read.
pub struct KeysKept {
    /// In the keychain, or, where that cannot be used, in the settings file as plain text.
    pub in_keychain: bool,
    /// Keys are in the keychain and it does not open.
    pub problem: Option<KeychainError>,
}

/// Says which keys are set, never the keys themselves, so a `{:?}` cannot print one.
impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let set = |k: &Option<String>| if k.is_some() { "<set>" } else { "<none>" };
        f.debug_struct("Settings")
            .field("alchemy_key", &set(&self.alchemy_key))
            .field("infura_key", &set(&self.infura_key))
            .field("trongrid_key", &set(&self.trongrid_key))
            .field("fastnear_key", &set(&self.fastnear_key))
            .field("blockscout_key", &set(&self.blockscout_key))
            .field("proxy", &set(&self.proxy))
            .field("label_updates", &self.label_updates)
            .field("keys_in_keychain", &self.keys_in_keychain.is_some())
            .finish()
    }
}

pub struct SettingsStore {
    path: Option<PathBuf>,
    /// The keychain the keys are in; `None` keeps them in the file.
    ring: Option<KeyRing>,
}

/// Top-level names of `settings.json` this version keeps. Any other name is a key of a
/// source the app no longer uses (ADR-0023, ADR-0179) and is dropped from the file.
const KNOWN: [&str; 8] = [
    "alchemy_key",
    "infura_key",
    "trongrid_key",
    "fastnear_key",
    "blockscout_key",
    "proxy",
    "label_updates",
    "keys_in_keychain",
];

/// One writer of the settings at a time in this process (two keys saved without waiting);
/// the lock file beside the settings does the same between the app and the CLI.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl SettingsStore {
    pub fn new(path: Option<PathBuf>) -> Self {
        SettingsStore { path, ring: None }
    }

    /// The settings of this file with their keys in `keychain`.
    pub fn with_keychain(path: Option<PathBuf>, keychain: Option<Arc<dyn Keychain>>) -> Self {
        let folder = path.as_deref().and_then(Path::parent);
        let ring = keychain
            .zip(folder)
            .map(|(keychain, folder)| KeyRing::new(keychain, folder));
        SettingsStore { path, ring }
    }

    /// The settings the desktop app of this user keeps, keys from this computer's keychain
    /// included: for the command line.
    pub fn of_this_user() -> Self {
        let path = ct_store::app_data_dir().map(|d| d.join("settings.json"));
        SettingsStore::with_keychain(path, crate::keychain::system())
    }

    /// The settings, or the defaults when there are none or the file cannot be read. Only
    /// for readers: whoever changes the settings uses [`Self::update`], which refuses to
    /// write over a file it could not read.
    pub fn load(&self) -> Settings {
        self.try_load().unwrap_or_default()
    }

    /// The settings: the defaults when no file exists; an error naming the file when it
    /// exists and cannot be read or is not what this version wrote. Such a file is never
    /// written over (it may hold keys and the proxy). Keys the keychain does not give now are
    /// not in it: [`Self::keys_kept`] says why.
    pub fn try_load(&self) -> Result<Settings> {
        let file = self.read_file()?;
        let Some(ring) = &self.ring else {
            return Ok(file);
        };
        let kept = ring.keys(file.keys_in_keychain).unwrap_or_default();
        Ok(kept.with_keys_of(&file).beside(&file))
    }

    /// Where the saved keys are now.
    pub fn keys_kept(&self) -> KeysKept {
        let file = self.read_file().unwrap_or_default();
        let Some(ring) = &self.ring else {
            return KeysKept {
                in_keychain: false,
                problem: None,
            };
        };
        let held = ring.keys(file.keys_in_keychain);
        KeysKept {
            in_keychain: held.is_ok() && !file.has_keys(),
            // No keychain, and none of the keys ever went into one: nothing is missing.
            problem: held
                .err()
                .filter(|e| *e != KeychainError::Absent || file.keys_in_keychain.is_some()),
        }
    }

    /// Ask the keychain again, at the person's word, and move into it what waits in the file.
    pub fn open_keychain(&self) -> Result<()> {
        if let Some(ring) = &self.ring {
            let _ = ring.read(self.read_file()?.keys_in_keychain, LONG_WAIT);
        }
        self.move_keys()
    }

    /// Move keys the file holds into the keychain, where that opens: at the start, for the keys an
    /// earlier version saved. They stay in the file until the keychain has given them back.
    pub fn move_keys(&self) -> Result<()> {
        if self.ring.is_some() && self.read_file()?.has_keys() {
            self.update(|_| ())?;
        }
        Ok(())
    }

    /// What the file itself says.
    fn read_file(&self) -> Result<Settings> {
        let Some(p) = &self.path else {
            return Ok(Settings::default());
        };
        let unusable = |why: String| {
            ServiceError::internal(format!(
                "the settings file {} cannot be used ({why}); it was left as it is: set it aside in Settings, or repair it",
                crate::error::file_name(p)
            ))
        };
        let bytes = match std::fs::read(p) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(unusable(e.to_string())),
        };
        // The reasons name a line and column, never the file's text: it holds keys.
        let raw: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|e| unusable(format!("not JSON at line {}", e.line())))?;
        let s: Settings = serde_json::from_value(raw.clone())
            .map_err(|_| unusable("a setting in it is not what this version writes".into()))?;
        // A key of a source the app no longer uses (ADR-0023) is not kept: the file is
        // written again without it.
        if raw
            .as_object()
            .is_some_and(|o| o.keys().any(|k| !KNOWN.contains(&k.as_str())))
        {
            self.write_again();
        }
        Ok(s)
    }

    /// The file as it is now, written without what this version does not know: under the locks of
    /// [`SettingsStore::update`], so that a change another window makes meanwhile is never lost. Where
    /// one is under way it is left to that change, or to the next reading.
    fn write_again(&self) {
        let Some(p) = &self.path else { return };
        let Ok(_one) = WRITING.try_lock() else {
            return;
        };
        let Ok(_lock) = crate::fsutil::FileLock::acquire(p.with_extension("lock"), "busy") else {
            return;
        };
        let now = std::fs::read(p).ok();
        if let Some(s) = now.and_then(|b| serde_json::from_slice::<Settings>(&b).ok()) {
            let _ = self.save(&s);
        }
    }

    /// The folder of a settings file that is there and cannot be read as settings, or `None`
    /// where nothing is wrong with it.
    pub fn damaged(&self) -> Option<PathBuf> {
        let folder = self.path.as_ref()?.parent()?.to_path_buf();
        self.read_file().is_err().then_some(folder)
    }

    /// Set a file that cannot be read as settings aside, under a name of its own beside it, so
    /// that fresh settings can be saved: its text, which may hold keys, stays as it is. A file
    /// that can be read is left alone. Returns the new name.
    pub fn set_aside(&self) -> Result<String> {
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let (Some(p), Some(folder)) = (&self.path, self.damaged()) else {
            return Err(ServiceError::invalid(
                "The settings file can be read: nothing was set aside.",
            ));
        };
        let _lock = crate::fsutil::FileLock::acquire(
            p.with_extension("lock"),
            "The settings are being changed by another OpenChainTrail window; try again.",
        )?;
        let name = (1..)
            .map(|n| match n {
                1 => "settings-damaged.json".to_string(),
                n => format!("settings-damaged-{n}.json"),
            })
            .find(|name| !folder.join(name).exists())
            .unwrap_or_default();
        std::fs::rename(p, folder.join(&name)).map_err(|e| {
            ServiceError::internal(format!("the settings file could not be set aside: {e}"))
        })?;
        Ok(name)
    }

    /// Delete the files a damaged settings file was set aside as (`set_aside`): they may hold keys and
    /// a proxy, and no page shows them. Only names of that form, beside the settings. How many.
    pub fn remove_set_aside(&self) -> std::io::Result<usize> {
        let Some(folder) = self.path.as_ref().and_then(|p| p.parent()) else {
            return Ok(0);
        };
        let entries = match std::fs::read_dir(folder) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            entries => entries?,
        };
        let mut removed = 0;
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let ours = name
                .to_str()
                .and_then(|n| n.strip_prefix("settings-damaged")?.strip_suffix(".json"))
                .is_some_and(|n| {
                    n.is_empty()
                        || n.strip_prefix('-')
                            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                });
            if ours && entry.file_type()?.is_file() {
                std::fs::remove_file(entry.path())?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// Change the settings: read again under a lock, changed by `change`, saved. So two
    /// changes at once never lose each other's (each reads what the other wrote), and a file
    /// that cannot be read is refused instead of being replaced by one setting.
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> Result<Settings> {
        let p = self
            .path
            .as_ref()
            .ok_or_else(|| ServiceError::internal("no user data folder to keep settings in"))?;
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(dir) = p.parent() {
            ct_store::create_private_dir(dir)?;
        }
        let _lock = crate::fsutil::FileLock::acquire(
            p.with_extension("lock"),
            "The settings are being changed by another OpenChainTrail window; try again.",
        )?;
        let file = self.read_file()?;
        let before = match &self.ring {
            None => file.clone(),
            Some(_) => self.try_load()?,
        };
        let mut after = before.clone();
        change(&mut after);
        let next = self.placed(&file, &before, &after)?;
        self.save(&next)?;
        Ok(after)
    }

    /// The file's next text after a change of the settings: without the keys where the keychain has
    /// taken them, else with those it does not hold.
    fn placed(&self, file: &Settings, before: &Settings, after: &Settings) -> Result<Settings> {
        let Some(ring) = &self.ring else {
            return Ok(after.clone());
        };
        let changed = before.keys() != after.keys();
        let mut next = file.clone().beside(after);
        next.keys_in_keychain = file.keys_in_keychain;
        if !changed && !file.has_keys() {
            return Ok(next);
        }
        let mut held = ring.keys(file.keys_in_keychain);
        // Saving or removing a key is worth asking a locked keychain again.
        if changed && held.is_err() {
            held = ring.read(file.keys_in_keychain, LONG_WAIT);
        }
        // Each change on its own: a key the keychain did not give before is not one removed.
        let apply = |mut keys: Settings| {
            let changes = before.keys().into_iter().zip(after.keys());
            for (key, (before, after)) in keys.keys_mut().into_iter().zip(changes) {
                if before != after {
                    key.clone_from(after);
                }
            }
            keys
        };
        let failed = match &held {
            Err(why) => why.clone(),
            Ok(kept) => {
                let keys = apply(kept.clone().with_keys_of(file)).only_keys();
                let stamp = keys.has_keys().then(now);
                match ring.write(&keys, stamp) {
                    Ok(()) => {
                        for key in next.keys_mut() {
                            *key = None;
                        }
                        next.keys_in_keychain = stamp;
                        return Ok(next);
                    }
                    Err(why) => why,
                }
            }
        };
        let removed = before
            .keys()
            .into_iter()
            .zip(after.keys())
            .any(|(b, a)| b.is_some() && a.is_none());
        // A key taken out of the file alone could come back from the keychain later.
        if removed && file.keys_in_keychain.is_some() && failed != KeychainError::Absent {
            return Err(ServiceError::internal(format!(
                "The key was not removed: it is in {}, and {failed}. Unlock it and try again.",
                crate::keychain::NAME
            )));
        }
        tracing::warn!(
            "API keys stay in the settings file: the keychain could not take them ({failed})"
        );
        Ok(apply(next))
    }

    /// Write the file itself, whole.
    pub fn save(&self, s: &Settings) -> Result<()> {
        let p = self
            .path
            .as_ref()
            .ok_or_else(|| ServiceError::internal("no user data folder to keep settings in"))?;
        if let Some(dir) = p.parent() {
            ct_store::create_private_dir(dir)?;
        }
        let json =
            serde_json::to_vec_pretty(s).map_err(|e| ServiceError::internal(e.to_string()))?;
        write_private(p, &json)?;
        Ok(())
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

/// The name of the temporary file a write of `path` goes through: unique per write, not only
/// per process, so two saves at once never share one.
fn temp_name(path: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    path.parent().unwrap_or(Path::new(".")).join(format!(
        ".settings.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Replace `path` atomically with a file only its owner can read (Linux, macOS), created
/// so from the start; no backup copy is kept (a removed key must not linger in one).
fn write_private(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = temp_name(path);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    {
        let mut f = o.open(&tmp)?;
        if let Err(e) = f.write_all(contents).and_then(|_| f.sync_all()) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_is_set_aside_whole_and_a_good_one_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(Some(path.clone()));
        // Nothing wrong with no file, nor with a good one.
        assert!(store.damaged().is_none() && store.set_aside().is_err());
        store.update(|s| s.proxy = Some("x".into())).unwrap();
        assert!(store.damaged().is_none() && store.set_aside().is_err());
        assert!(path.exists());
        for name in ["settings-damaged.json", "settings-damaged-2.json"] {
            let half = "{ \"alchemy_key\": \"abc";
            std::fs::write(&path, half).unwrap();
            assert_eq!(store.damaged().as_deref(), Some(dir.path()));
            assert!(store.update(|s| s.proxy = None).is_err());
            assert_eq!(store.set_aside().unwrap(), name);
            assert_eq!(
                std::fs::read_to_string(dir.path().join(name)).unwrap(),
                half
            );
            assert!(store.damaged().is_none());
            store.update(|s| s.proxy = None).unwrap();
        }
    }

    #[test]
    fn debug_never_prints_a_key() {
        let s = Settings {
            alchemy_key: Some("secret-alchemy-key".into()),
            infura_key: Some("secret-infura-key".into()),
            ..Default::default()
        };
        let printed = format!("{s:?}");
        assert!(!printed.contains("secret"), "{printed}");
        assert!(
            printed.contains("<set>") && printed.contains("<none>"),
            "{printed}"
        );
    }

    #[test]
    fn the_key_is_kept_owner_only_and_removable() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(Some(dir.path().join("settings.json")));
        assert!(store.load().alchemy_key.is_none());
        store
            .save(&Settings {
                alchemy_key: Some("K".repeat(34)),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            store.load().alchemy_key.as_deref(),
            Some("K".repeat(34).as_str())
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("settings.json"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        store.save(&Settings::default()).unwrap();
        assert!(store.load().alchemy_key.is_none());
        // No copy of the old key anywhere in the folder.
        for e in std::fs::read_dir(dir.path()).unwrap() {
            let text = std::fs::read_to_string(e.unwrap().path()).unwrap_or_default();
            assert!(!text.contains(&"K".repeat(34)));
        }
    }

    #[test]
    fn keys_of_sources_no_longer_used_are_dropped_from_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let old = "Q".repeat(34);
        std::fs::write(
            &path,
            format!(r#"{{"retired_key":"{old}","alchemy_key":"A"}}"#),
        )
        .unwrap();
        let store = SettingsStore::new(Some(path.clone()));
        // While another test changes its settings, the writing is left to the next reading.
        let mut text = String::new();
        for _ in 0..500 {
            assert_eq!(store.load().alchemy_key.as_deref(), Some("A"));
            text = std::fs::read_to_string(&path).unwrap();
            if !text.contains(&old) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!text.contains(&old), "{text}");
        assert!(text.contains("alchemy_key"));
    }

    #[test]
    fn a_file_holding_a_proxy_is_not_written_again_by_reading_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let text = r#"{"alchemy_key":"k","proxy":"socks5h://127.0.0.1:9050"}"#;
        std::fs::write(&path, text).unwrap();
        let store = SettingsStore::new(Some(path.clone()));
        let s = store.load();
        assert_eq!(s.proxy.as_deref(), Some("socks5h://127.0.0.1:9050"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::new(Some(path.clone()));
        for text in [
            // One field of another type (a newer version's, a slip of the hand).
            r#"{"alchemy_key":5,"infura_key":"k","proxy":"socks5h://127.0.0.1:9050"}"#,
            // An unknown name beside it: still no rewrite.
            r#"{"alchemy_key":5,"later":"x","infura_key":"k"}"#,
            // Not JSON at all (a cut file).
            r#"{"alchemy_key":"SECRETKEY","infura"#,
        ] {
            std::fs::write(&path, text).unwrap();
            let e = store.try_load().unwrap_err().to_string();
            assert!(e.contains("settings.json"), "{e}");
            assert!(!e.contains("SECRETKEY"), "{e}");
            assert!(store.load().infura_key.is_none());
            let e = store
                .update(|s| s.trongrid_key = Some("t".into()))
                .unwrap_err();
            assert!(e.to_string().contains("left as it is"), "{e}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        }
        // No file at all is the defaults, and a change is saved.
        std::fs::remove_file(&path).unwrap();
        assert!(store.try_load().unwrap().proxy.is_none());
        store.update(|s| s.proxy = Some("p".into())).unwrap();
        assert_eq!(store.load().proxy.as_deref(), Some("p"));
        // The lock file is removed on release where that is safe to tell (Unix); on Windows
        // the empty file stays by design (`FileLock`'s `Drop`).
        #[cfg(unix)]
        assert!(!path.with_extension("lock").exists());
    }

    #[test]
    fn changes_made_at_once_keep_each_other() {
        let dir = tempfile::tempdir().unwrap();
        let store = std::sync::Arc::new(SettingsStore::new(Some(dir.path().join("settings.json"))));
        let threads: Vec<_> = (0..5)
            .map(|i| {
                let store = store.clone();
                std::thread::spawn(move || {
                    for n in 0..10 {
                        let v = Some(format!("{i}-{n}"));
                        store
                            .update(|s| match i {
                                0 => s.alchemy_key = v,
                                1 => s.infura_key = v,
                                2 => s.trongrid_key = v,
                                3 => s.fastnear_key = v,
                                _ => s.blockscout_key = v,
                            })
                            .unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let s = store.load();
        assert_eq!(s.alchemy_key.as_deref(), Some("0-9"));
        assert_eq!(s.infura_key.as_deref(), Some("1-9"));
        assert_eq!(s.trongrid_key.as_deref(), Some("2-9"));
        assert_eq!(s.fastnear_key.as_deref(), Some("3-9"));
        assert_eq!(s.blockscout_key.as_deref(), Some("4-9"));
    }

    /// Tronscan's key, which an earlier version kept (ADR-0179), leaves the file.
    #[test]
    fn the_key_of_a_source_no_longer_used_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"trongrid_key":"GRID","tronscan_key":"SCAN"}"#).unwrap();
        let store = SettingsStore::new(Some(path.clone()));
        let kept = || std::fs::read_to_string(&path).unwrap().contains("SCAN");
        {
            let _another_change = WRITING.lock().unwrap_or_else(|e| e.into_inner());
            assert_eq!(store.load().trongrid_key.as_deref(), Some("GRID"));
            assert!(
                kept(),
                "left to the next reading while a change is under way"
            );
        }
        for _ in 0..500 {
            assert_eq!(store.load().trongrid_key.as_deref(), Some("GRID"));
            if !kept() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("the old key is still in the file");
    }

    #[test]
    fn two_writes_never_share_a_temporary_file() {
        let path = Path::new("settings.json");
        assert_ne!(temp_name(path), temp_name(path));
    }

    use crate::keychain::testing::Memory;

    /// The settings of a folder with this keychain, as one start of the program opens them.
    fn started(dir: &Path, keychain: &Arc<Memory>) -> SettingsStore {
        let path = Some(dir.join("settings.json"));
        let store = SettingsStore::with_keychain(path, Some(keychain.clone()));
        store.move_keys().unwrap();
        store
    }

    fn file(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("settings.json")).unwrap_or_default()
    }

    const OLD_FILE: &str = r#"{"alchemy_key":"ALCHEMYKEY","fastnear_key":"TRONKEY","proxy":"socks5h://127.0.0.1:9050","label_updates":false}"#;

    #[test]
    fn keys_an_earlier_version_saved_move_into_the_keychain_and_leave_the_file() {
        let (dir, keychain) = (tempfile::tempdir().unwrap(), Arc::new(Memory::default()));
        std::fs::write(dir.path().join("settings.json"), OLD_FILE).unwrap();
        let store = started(dir.path(), &keychain);
        let s = store.load();
        assert_eq!(s.alchemy_key.as_deref(), Some("ALCHEMYKEY"));
        assert_eq!(s.fastnear_key.as_deref(), Some("TRONKEY"));
        assert_eq!(s.proxy.as_deref(), Some("socks5h://127.0.0.1:9050"));
        assert_eq!(s.label_updates, Some(false));
        assert!(store.keys_kept().in_keychain && store.keys_kept().problem.is_none());
        // No key is left in any file of the folder, and only keys are in the keychain.
        for e in std::fs::read_dir(dir.path()).unwrap() {
            let text = std::fs::read_to_string(e.unwrap().path()).unwrap_or_default();
            assert!(!text.contains("KEY\""), "{text}");
        }
        assert!(file(dir.path()).contains("9050"));
        assert!(keychain.text().contains("ALCHEMYKEY") && !keychain.text().contains("9050"));
        // The next start finds them, asks once, and saves nothing again.
        let before = file(dir.path());
        let reads = |k: &Memory| k.reads.load(std::sync::atomic::Ordering::SeqCst);
        let asked = reads(&keychain);
        let store = started(dir.path(), &keychain);
        for _ in 0..5 {
            assert_eq!(store.load().alchemy_key.as_deref(), Some("ALCHEMYKEY"));
        }
        assert_eq!(reads(&keychain), asked + 1);
        assert_eq!(file(dir.path()), before);
    }

    #[test]
    fn a_keychain_that_does_not_take_the_keys_leaves_them_in_the_file() {
        for why in [KeychainError::Absent, KeychainError::Refused("x".into())] {
            let (dir, keychain) = (tempfile::tempdir().unwrap(), Arc::new(Memory::default()));
            std::fs::write(dir.path().join("settings.json"), OLD_FILE).unwrap();
            keychain.fail(Some(why.clone()));
            let store = started(dir.path(), &keychain);
            assert_eq!(store.load().alchemy_key.as_deref(), Some("ALCHEMYKEY"));
            assert!(!store.keys_kept().in_keychain);
            // Keys go on being saved and removed there.
            store
                .update(|s| s.infura_key = Some("INFURA".into()))
                .unwrap();
            store.update(|s| s.fastnear_key = None).unwrap();
            let s = store.load();
            assert_eq!(s.infura_key.as_deref(), Some("INFURA"));
            assert!(s.fastnear_key.is_none() && !file(dir.path()).contains("TRONKEY"));
            // It opens at a later start: they move then.
            keychain.fail(None);
            let store = started(dir.path(), &keychain);
            assert_eq!(store.load().infura_key.as_deref(), Some("INFURA"));
            assert!(!file(dir.path()).contains("INFURA"));
        }
        // One that reads and cannot write (full, or read-only) as well.
        let (dir, keychain) = (tempfile::tempdir().unwrap(), Arc::new(Memory::default()));
        std::fs::write(dir.path().join("settings.json"), OLD_FILE).unwrap();
        *keychain.fails_to_write.lock().unwrap() = true;
        let store = started(dir.path(), &keychain);
        assert_eq!(store.load().alchemy_key.as_deref(), Some("ALCHEMYKEY"));
        assert!(file(dir.path()).contains("ALCHEMYKEY") && !store.keys_kept().in_keychain);
    }

    /// An answer that comes only after the program has started: the keys are used from then on,
    /// not only said to be there.
    #[test]
    fn keys_read_late_are_used_as_soon_as_they_are_said_to_be_there() {
        let (dir, keychain) = (tempfile::tempdir().unwrap(), Arc::new(Memory::default()));
        std::fs::write(dir.path().join("settings.json"), OLD_FILE).unwrap();
        started(dir.path(), &keychain);
        keychain.fail(Some(KeychainError::Waiting));
        let config = crate::ServiceConfig {
            keychain: Some(keychain.clone()),
            ..crate::ServiceConfig::in_folder(dir.path())
        };
        let source = Box::new(ct_trace::testing::MemoryBitcoin::new([]));
        let service = crate::AppService::with_provider(source, config, None).unwrap();
        let in_use = || service.alchemy_key.read().unwrap().clone();
        assert!(!service.settings_get().alchemy_key_set && in_use().is_none());
        // The answer arrives on its own thread, as it does after the short wait.
        keychain.fail(None);
        service.settings.open_keychain().unwrap();
        assert!(in_use().is_none());
        assert!(service.settings_get().alchemy_key_set);
        assert_eq!(in_use().as_deref(), Some("ALCHEMYKEY"));
    }

    #[test]
    fn a_locked_keychain_loses_no_key_and_says_so() {
        let (dir, keychain) = (tempfile::tempdir().unwrap(), Arc::new(Memory::default()));
        std::fs::write(dir.path().join("settings.json"), OLD_FILE).unwrap();
        started(dir.path(), &keychain);
        let locked = KeychainError::Refused("locked".into());
        keychain.fail(Some(locked.clone()));
        let store = started(dir.path(), &keychain);
        assert!(store.load().alchemy_key.is_none());
        assert_eq!(store.keys_kept().problem, Some(locked));
        // Another setting is saved without touching them.
        store.update(|s| s.proxy = None).unwrap();
        assert!(store.load().proxy.is_none());
        // A key typed now waits in the file, and wins over the one in the keychain.
        store
            .update(|s| s.alchemy_key = Some("NEWER".into()))
            .unwrap();
        assert_eq!(store.load().alchemy_key.as_deref(), Some("NEWER"));
        // Removed while the keychain is shut, the older one would come back: refused.
        let e = store.update(|s| s.alchemy_key = None).unwrap_err();
        assert!(e.to_string().contains("not removed"), "{e}");
        // Opened at the person's word: all keys are there and the file holds none.
        keychain.fail(None);
        store.open_keychain().unwrap();
        let s = store.load();
        assert_eq!(s.alchemy_key.as_deref(), Some("NEWER"));
        assert_eq!(s.fastnear_key.as_deref(), Some("TRONKEY"));
        assert!(store.keys_kept().in_keychain && !file(dir.path()).contains("NEWER"));
    }

    #[test]
    fn a_keychain_gone_for_this_session_is_said_where_it_holds_keys() {
        let (dir, keychain) = (tempfile::tempdir().unwrap(), Arc::new(Memory::default()));
        keychain.fail(Some(KeychainError::Absent));
        assert!(started(dir.path(), &keychain).keys_kept().problem.is_none());
        keychain.fail(None);
        let store = started(dir.path(), &keychain);
        store.update(|s| s.alchemy_key = Some("K".into())).unwrap();
        keychain.fail(Some(KeychainError::Absent));
        let store = started(dir.path(), &keychain);
        assert_eq!(store.keys_kept().problem, Some(KeychainError::Absent));
    }

    #[test]
    fn a_removed_key_leaves_the_keychain_and_the_last_one_takes_the_entry_with_it() {
        let (dir, keychain) = (tempfile::tempdir().unwrap(), Arc::new(Memory::default()));
        std::fs::write(dir.path().join("settings.json"), OLD_FILE).unwrap();
        let store = started(dir.path(), &keychain);
        // Another window, or the command line, that has read the keys already.
        let other = started(dir.path(), &keychain);
        assert!(other.load().alchemy_key.is_some());
        store.update(|s| s.alchemy_key = None).unwrap();
        assert!(!keychain.text().contains("ALCHEMYKEY"));
        assert!(other.load().alchemy_key.is_none());
        other.update(|s| s.fastnear_key = None).unwrap();
        assert!(store.load().fastnear_key.is_none());
        assert!(keychain.entries.lock().unwrap().is_empty());
        assert!(!file(dir.path()).contains("keys_in_keychain"));
    }

    #[test]
    fn two_data_folders_share_no_key_and_a_damaged_file_costs_none() {
        let keychain = Arc::new(Memory::default());
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        started(a.path(), &keychain)
            .update(|s| s.infura_key = Some("OF A".into()))
            .unwrap();
        assert!(started(b.path(), &keychain).load().infura_key.is_none());
        std::fs::write(a.path().join("settings.json"), "{ cut").unwrap();
        let store = SettingsStore::with_keychain(
            Some(a.path().join("settings.json")),
            Some(keychain.clone()),
        );
        assert!(store.try_load().is_err() && store.damaged().is_some());
        store.set_aside().unwrap();
        assert_eq!(store.load().infura_key.as_deref(), Some("OF A"));
    }
}
