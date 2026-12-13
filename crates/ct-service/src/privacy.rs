//! Privacy settings (independent review 2026-12-13, security m2 and m3): the proxy every
//! request goes through, and "Forget my data", which empties the lookup cache and the log.

use crate::error::{Result, ServiceError};
use crate::views::{ForgetView, SetProxyRequest, SettingsView};
use crate::{AppService, logfile};

impl AppService {
    /// Save the proxy every request goes through (an empty one removes it). It is checked
    /// first, and applies when the app starts again: the clients of this run are already made.
    pub fn settings_set_proxy(&self, req: SetProxyRequest) -> Result<SettingsView> {
        let mut s = self.settings.load();
        let text = req.proxy.trim();
        s.proxy = if text.is_empty() {
            None
        } else {
            Some(ct_providers::parse_proxy(text).map_err(ServiceError::invalid)?)
        };
        self.settings.save(&s)?;
        Ok(self.settings_get())
    }

    /// Forget my data: every cached lookup (addresses, transactions, histories) and the log
    /// file are removed. Case files, settings and the user's own labels are kept; the answer
    /// says where the cases are, so they can be deleted on purpose.
    pub fn data_forget(&self) -> Result<ForgetView> {
        let cache_rows = match &self.store {
            Some(store) => Some(store.clear().map_err(|e| {
                ServiceError::internal(format!("the lookup cache could not be cleared: {e}"))
            })?),
            None => None,
        };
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

#[cfg(test)]
mod tests {
    use crate::ServiceConfig;
    use crate::views::SetProxyRequest;

    fn service(dir: &std::path::Path) -> crate::AppService {
        let provider = ct_trace::testing::MemoryBitcoin::new([]);
        crate::AppService::with_provider(
            Box::new(provider),
            ServiceConfig {
                settings: Some(dir.join("settings.json")),
                cases: Some(dir.join("cases")),
                log_file: Some(dir.join("chaintrail.log")),
                ..ServiceConfig::default()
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
        let v = svc
            .settings_set_proxy(SetProxyRequest { proxy: " ".into() })
            .unwrap();
        assert!(v.proxy.is_none());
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
