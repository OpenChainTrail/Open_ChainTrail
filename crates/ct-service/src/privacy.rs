//! Privacy settings: the proxy every
//! request goes through, and "Forget my data", which empties the lookup cache and the log.

use crate::error::{Result, ServiceError};
use crate::views::{ForgetView, SetProxyRequest, SettingsView, TraceData};
use crate::work::Work;
use crate::{AppService, logfile};

/// Said by every lookup refused because a proxy was saved that this run does not use yet.
pub const PROXY_PENDING: &str = "the proxy in Settings was set or changed since OpenChainTrail started, and it applies when OpenChainTrail starts again. Start OpenChainTrail again to go on (or put the proxy back as it was); until then no lookup is sent, so none goes around the proxy you asked for";

/// From now on this run refuses every request before it is sent, saying `why`: for the check
/// that an installed app opens (ADR-0157).
pub fn send_nothing(why: &str) {
    ct_providers::set_proxy_pending(Some(why.to_string()));
}

impl AppService {
    /// Save the proxy every request goes through (an empty one removes it). It is checked
    /// first, and applies when the app starts again: the clients of this run are already made.
    pub fn settings_set_proxy(&self, req: SetProxyRequest) -> Result<SettingsView> {
        let text = req.proxy.trim();
        let proxy = if text.is_empty() {
            None
        } else {
            Some(ct_providers::parse_proxy(text).map_err(ServiceError::invalid)?)
        };
        self.settings.update(|s| s.proxy = proxy.clone())?;
        // The clients already made keep the connection of the start. A proxy set or changed
        // now applies when the app starts again, and until then nothing is sent: a lookup
        // never goes out directly, or through the old proxy, after another was asked for.
        // A proxy removed leaves the run as it is (its requests still go through it).
        let pending = match &proxy {
            Some(saved) if ct_providers::configured_proxy().as_ref() != Some(saved) => {
                Some(PROXY_PENDING.to_string())
            }
            _ => None,
        };
        ct_providers::set_proxy_pending(pending);
        Ok(self.settings_get())
    }

    /// At a trace's end: where "Forget my data" was pressed while it ran, its result and the facts
    /// it read are not kept (it is still shown on the page that asked for it, without them).
    pub(crate) fn keep_nothing_forgotten(
        &self,
        work: &Work<'_>,
        key: Option<String>,
        data: Option<&mut TraceData>,
    ) {
        if !work.forgotten() {
            return;
        }
        self.recent.remove(key);
        if let Some(id) = data.and_then(|d| d.evidence.take()) {
            self.evidence.remove(&id);
        }
    }

    /// Forget my data: every cached lookup (addresses, transactions, histories) and the log
    /// file are removed. Case files, settings and the user's own labels are kept, and Settings
    /// says so for each (`components/Privacy.tsx`, PRIVACY.md); the answer says where the cases
    /// are, so they can be deleted on purpose.
    pub fn data_forget(&self) -> Result<ForgetView> {
        // First, so that a trace still running keeps nothing when it ends (`work.rs`).
        self.forgets.pressed();
        // Traces held to be shown again are lookups too, and so are the facts they read and the
        // answers held as received for evidence bundles (ADR-0072).
        self.recent.clear().map_err(|e| {
            ServiceError::internal(format!(
                "a finished trace kept to be shown again could not be deleted: {}",
                e.kind()
            ))
        })?;
        self.evidence.clear();
        // A watched wallet is looked up again and again: with the lookups its watch ends too.
        self.watch.forget().map_err(|e| {
            ServiceError::internal(format!(
                "the list of watched wallets could not be deleted: {}",
                e.kind()
            ))
        })?;
        let cache_rows = match &self.store {
            Some(store) => Some(store.clear().map_err(|e| {
                ServiceError::internal(format!("the lookup cache could not be cleared: {e}"))
            })?),
            None => None,
        };
        // Copies of a damaged cache moved aside at an earlier start hold lookups too.
        let broken_copies = match &self.cache_file {
            Some(path) => remove_broken_copies(path).map_err(|e| {
                ServiceError::internal(format!(
                    "an earlier copy of the lookup cache could not be deleted: {e}"
                ))
            })?,
            None => 0,
        };
        if broken_copies > 0 {
            tracing::info!("{broken_copies} earlier copies of the lookup cache deleted");
        }
        // A damaged settings file set aside at an earlier start holds what it held, keys included.
        self.settings.remove_set_aside().map_err(|e| {
            ServiceError::internal(format!(
                "a damaged settings file set aside earlier could not be deleted: {e}"
            ))
        })?;
        let log_cleared = match &self.config.log_file {
            Some(path) => {
                logfile::forget(path).map_err(|e| {
                    ServiceError::internal(format!("the log file could not be emptied: {e}"))
                })?;
                true
            }
            None => false,
        };
        let (cases_kept, cases_folder) = match &self.cases {
            Some(c) => {
                let list = c.list();
                (list.cases.len(), Some(list.folder))
            }
            None => (0, None),
        };
        Ok(ForgetView {
            cache_rows,
            log_cleared,
            cases_kept,
            cases_folder,
        })
    }
}

/// Deletes the copies `open_cache` moved a damaged cache to (`<name>.broken-<time>`, with
/// SQLite's `-wal` and `-shm` beside them) and says how many files went. Only files of
/// exactly that name beside the cache.
fn remove_broken_copies(cache: &std::path::Path) -> std::io::Result<usize> {
    let (Some(dir), Some(stem)) = (cache.parent(), cache.file_stem().and_then(|s| s.to_str()))
    else {
        return Ok(0);
    };
    let prefix = format!("{stem}.broken-");
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    let mut removed = 0;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(&prefix)) else {
            continue;
        };
        let stamp = rest
            .strip_suffix("-wal")
            .or_else(|| rest.strip_suffix("-shm"))
            .unwrap_or(rest);
        if stamp.is_empty() || !stamp.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if entry.file_type()?.is_file() {
            std::fs::remove_file(entry.path())?;
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use crate::ServiceConfig;
    use crate::views::SetProxyRequest;

    fn service(dir: &std::path::Path) -> crate::AppService {
        let provider = ct_trace::testing::MemoryBitcoin::new([]);
        crate::AppService::with_provider(
            Box::new(provider),
            ServiceConfig {
                log_file: Some(dir.join("chaintrail.log")),
                ..ServiceConfig::in_folder(dir)
            },
            None,
        )
        .unwrap()
    }

    #[test]
    fn a_proxy_is_checked_saved_shown_without_its_password_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let svc = service(dir.path());
        assert!(
            svc.settings_set_proxy(SetProxyRequest {
                proxy: "127.0.0.1:9150".into()
            })
            .is_err()
        );
        let v = svc
            .settings_set_proxy(SetProxyRequest {
                proxy: "socks5h://me:secret@127.0.0.1:9150".into(),
            })
            .unwrap();
        assert_eq!(
            v.proxy.as_deref(),
            Some("socks5h://me:(password hidden)@127.0.0.1:9150")
        );
        let file = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
        assert!(file.contains("socks5h://me:secret@127.0.0.1:9150"));
        // Saved while the run connects another way: from now on nothing is sent, and the
        // settings say so.
        assert!(v.proxy_pending);
        assert!(
            ct_providers::proxy_pending()
                .is_some_and(|r| r.contains("applies when OpenChainTrail starts again"))
        );
        let v = svc
            .settings_set_proxy(SetProxyRequest { proxy: " ".into() })
            .unwrap();
        assert!(v.proxy.is_none());
        // Removed again: the run is as it started, and lookups go on.
        assert!(!v.proxy_pending);
        assert!(ct_providers::proxy_pending().is_none());
    }

    /// "Forget my data" also deletes the copies of a damaged cache moved aside earlier: they
    /// hold lookups too. So does it a damaged settings file set aside, which holds keys.
    #[test]
    fn forget_deletes_the_copies_of_a_damaged_cache_and_settings() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache.sqlite");
        let provider = ct_trace::testing::MemoryBitcoin::new([]);
        let svc = crate::AppService::with_provider(
            Box::new(provider),
            ServiceConfig::in_folder(dir.path()),
            Some(cache.clone()),
        )
        .unwrap();
        let gone = [
            "cache.broken-1",
            "cache.broken-1765900000",
            "cache.broken-1-wal",
            "cache.broken-1-shm",
            "settings-damaged.json",
            "settings-damaged-2.json",
        ];
        let kept = [
            "cache.sqlite",
            "cache.broken-",
            "cache.broken-x",
            "other.broken-1",
            "settings.json",
            "settings-damaged-.json",
            "settings-damaged-mine.json",
        ];
        for name in gone.iter().chain(&kept) {
            std::fs::write(dir.path().join(name), "{}").unwrap();
        }
        svc.data_forget().unwrap();
        for name in gone {
            assert!(!dir.path().join(name).exists(), "{name}");
        }
        for name in kept {
            assert!(dir.path().join(name).exists(), "{name}");
        }
    }

    #[test]
    fn forget_empties_the_log_and_keeps_the_cases() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("chaintrail.log");
        std::fs::write(&log, "WARN something\n").unwrap();
        std::fs::write(crate::logfile::older(&log), "WARN older\n").unwrap();
        let svc = service(dir.path());
        svc.case_create(crate::cases::CaseCreateRequest {
            title: "Kept".into(),
            notes: None,
        })
        .unwrap();
        let v = svc.data_forget().unwrap();
        assert!(v.log_cleared);
        assert_eq!(v.cache_rows, None);
        assert_eq!(v.cases_kept, 1);
        assert_eq!(std::fs::metadata(&log).unwrap().len(), 0);
        assert!(!crate::logfile::older(&log).exists());
    }
}
