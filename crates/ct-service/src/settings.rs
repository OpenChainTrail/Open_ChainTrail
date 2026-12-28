//! The user's settings, kept on this computer (`settings.json` in the app's data folder): the
//! Alchemy key Ethereum is read with and the Infura key its facts are verified with
//! (ADR-0023), and the optional TronGrid and Tronscan keys that raise their limits
//! (ADR-0020), and FastNEAR's, which does the same for NEAR's ledger (ADR-0125). A key is never
//! sent to the UI or written to a log; on Linux and macOS the file is readable by its owner only.
//! Beside them the switch of the weekly label update (ADR-0130).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Result, ServiceError};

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
    /// Tronscan's key (optional): sent to apilist.tronscanapi.com in a header (ADR-0020).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tronscan_key: Option<String>,
    /// FastNEAR's key (optional): sent to its hosts in a header (ADR-0125).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fastnear_key: Option<String>,
    /// The proxy every request goes through (http, https or socks5h, the last for
    /// Tor); applies when the app starts. It may hold a password, so it is shown without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    /// Look for new labels once a week without being asked (ADR-0130); on unless switched off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_updates: Option<bool>,
}

/// Says which keys are set, never the keys themselves, so a `{:?}` cannot print one.
impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let set = |k: &Option<String>| if k.is_some() { "<set>" } else { "<none>" };
        f.debug_struct("Settings")
            .field("alchemy_key", &set(&self.alchemy_key))
            .field("infura_key", &set(&self.infura_key))
            .field("trongrid_key", &set(&self.trongrid_key))
            .field("tronscan_key", &set(&self.tronscan_key))
            .field("fastnear_key", &set(&self.fastnear_key))
            .field("proxy", &set(&self.proxy))
            .field("label_updates", &self.label_updates)
            .finish()
    }
}

pub struct SettingsStore {
    path: Option<PathBuf>,
}

/// Top-level names of `settings.json` this version keeps. Any other name is a key of a
/// source the app no longer uses (ADR-0023) and is dropped from the file.
const KNOWN: [&str; 7] = [
    "alchemy_key",
    "infura_key",
    "trongrid_key",
    "tronscan_key",
    "fastnear_key",
    "proxy",
    "label_updates",
];

/// One writer of the settings at a time in this process (two keys saved without waiting);
/// the lock file beside the settings does the same between the app and the CLI.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl SettingsStore {
    pub fn new(path: Option<PathBuf>) -> Self {
        SettingsStore { path }
    }

    /// The settings, or the defaults when there are none or the file cannot be read. Only
    /// for readers: whoever changes the settings uses [`Self::update`], which refuses to
    /// write over a file it could not read.
    pub fn load(&self) -> Settings {
        self.try_load().unwrap_or_default()
    }

    /// The settings: the defaults when no file exists; an error naming the file when it
    /// exists and cannot be read or is not what this version wrote. Such a file is never
    /// written over (it may hold keys and the proxy).
    pub fn try_load(&self) -> Result<Settings> {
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
            let _ = self.save(&s);
        }
        Ok(s)
    }

    /// The folder of a settings file that is there and cannot be read as settings, or `None`
    /// where nothing is wrong with it.
    pub fn damaged(&self) -> Option<PathBuf> {
        let folder = self.path.as_ref()?.parent()?.to_path_buf();
        self.try_load().is_err().then_some(folder)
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
        let mut s = self.try_load()?;
        change(&mut s);
        self.save(&s)?;
        Ok(s)
    }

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
        assert_eq!(store.load().alchemy_key.as_deref(), Some("A"));
        let text = std::fs::read_to_string(&path).unwrap();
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
        let threads: Vec<_> = (0..4)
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
                                _ => s.tronscan_key = v,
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
        assert_eq!(s.tronscan_key.as_deref(), Some("3-9"));
    }

    #[test]
    fn two_writes_never_share_a_temporary_file() {
        let path = Path::new("settings.json");
        assert_ne!(temp_name(path), temp_name(path));
    }
}
