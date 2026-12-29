//! `--open-check <folder>`: the installed app checks that it opens (ADR-0157). The build's
//! machines install each finished installer and start the program this way; nobody else needs it.
//!
//! The app starts as it always does, with three differences: its files are in the folder given,
//! never the person's own; every request is refused before it is sent; and a report is written
//! into that folder without asking where. `open_check.js` then goes through the page as a person
//! would: the start page, a stored trace, its graph, a report saved as HTML and as PDF. What was
//! seen is in the folder's `steps.txt`, a line each, and the end in `result.txt`: "passed", or
//! "failed: " and why. No end within two minutes is a failure too.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use ct_service::cases::{CaseAddTraceRequest, CaseCreateRequest, TraceKind};
use ct_service::{AppService, ServiceConfig};
use serde::Deserialize;
use tauri::{Listener, Manager};

const ARGUMENT: &str = "--open-check";
/// How long the whole check may take.
const LIMIT: Duration = Duration::from_secs(120);
/// The stored trace, put into the folder by whoever starts the check: a `TraceView` as the app
/// saves one (the repository's `app/ui/fixtures/btc_trace_forward.json`).
const TRACE: &str = "trace.json";
/// An address that only the file of address sets names (`list-114`, first of its Ethereum
/// part): that it is found shows the file was installed, read and searched.
const IN_THE_SETS: &str = "0x00038b73e7322d7f4ad657060082530193092941";

/// What the page says (`open_check.js`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Said {
    Step(String),
    /// What it is waiting for, said again and again.
    Waiting(String),
    Failed(String),
    Done,
}

#[derive(Debug, Clone)]
pub struct OpenCheck {
    folder: PathBuf,
    waiting: Arc<Mutex<String>>,
    /// The program once its window runs: it is then ended from its own loop.
    app: Arc<OnceLock<tauri::AppHandle>>,
}

impl OpenCheck {
    /// The check asked for on the command line, if one is.
    /// An argument need not be text: a file's name on Linux is any bytes.
    pub fn asked<A: Into<std::ffi::OsString>>(args: impl Iterator<Item = A>) -> Option<Self> {
        let mut args = args.map(Into::into);
        args.find(|a| a == ARGUMENT)?;
        let folder = PathBuf::from(args.next().unwrap_or_else(|| "open-check".into()));
        let _ = std::fs::create_dir_all(folder.join("saved"));
        let _ = std::fs::remove_file(folder.join("result.txt"));
        Some(OpenCheck {
            folder,
            waiting: Arc::new(Mutex::new("the window".into())),
            app: Arc::default(),
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The service's files under the check's folder, and nothing sent.
    pub fn config(&self) -> ServiceConfig {
        ct_service::send_nothing("the check that the app opens sends nothing");
        ServiceConfig::in_folder(&self.folder.join("data"))
    }

    /// The labels' file is searched and the trace stored; the script for the page.
    pub fn prepare(&self, service: &AppService) -> Result<String, String> {
        self.step("the program started");
        let asked = serde_json::json!({ "address": IN_THE_SETS, "chain": "ethereum" });
        let asked = serde_json::from_value(asked).map_err(|e| e.to_string())?;
        let labels = service.label_lookup(asked);
        match labels {
            Ok(l) if !l.is_empty() => self.step("the label file"),
            Ok(_) => return Err("the label file does not name an address it holds".into()),
            Err(e) => return Err(format!("the label file: {e}")),
        }
        let text = std::fs::read_to_string(self.folder.join(TRACE))
            .map_err(|e| format!("{TRACE} in the check's folder: {e}"))?;
        let view: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{TRACE}: {e}"))?;
        // A coin is named "<transaction>:<output>".
        let seed = view["report"]["seed"].as_str().unwrap_or_default();
        let (txid, vout) = seed.split_once(':').unwrap_or((seed, "0"));
        let request = serde_json::json!({
            "txid": txid,
            "vout": vout.parse::<u32>().unwrap_or(0),
            "direction": "forward",
        });
        let stored = service
            .case_create(CaseCreateRequest {
                title: "Opening check".into(),
                notes: None,
            })
            .and_then(|case| {
                service.case_add_trace(CaseAddTraceRequest {
                    id: case.id,
                    kind: TraceKind::Bitcoin,
                    request,
                    view,
                    view_state: None,
                    title: None,
                    note: None,
                })
            })
            .map_err(|e| format!("storing the trace: {e}"))?;
        let link = format!("#/case/{}/trace/{}", stored.id, stored.traces[0].id);
        Ok(format!(
            "window.__OPEN_CHECK__ = {};\n{}",
            serde_json::json!({ "traceLink": link, "saved": [] }),
            include_str!("open_check.js")
        ))
    }

    /// Listens to the page, and ends the program with the result.
    pub fn watch(&self, app: &tauri::AppHandle) {
        let _ = self.app.set(app.clone());
        let check = self.clone();
        app.listen_any("open-check", move |e| {
            match serde_json::from_str(e.payload()) {
                Ok(Said::Step(name)) => check.step(&name),
                Ok(Said::Waiting(what)) => {
                    *check.waiting.lock().unwrap_or_else(PoisonError::into_inner) = what;
                }
                Ok(Said::Failed(why)) => check.close(Err(why)),
                Ok(Said::Done) => check.close(check.reports()),
                Err(e) => check.close(Err(format!("the page said something unknown: {e}"))),
            }
        });
        let check = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(LIMIT);
            let waiting = check.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            let waiting = waiting.clone();
            check.close(Err(format!(
                "no answer in {} seconds, waiting for {waiting}",
                LIMIT.as_secs()
            )));
            // A window that hangs does not close either.
            std::thread::sleep(Duration::from_secs(5));
            std::process::exit(1);
        });
    }

    /// Writes a file the page saves into the folder, instead of where a person would choose,
    /// and tells the script. (The page says it too, but not in every window size.)
    pub fn save(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.folder.join("saved").join(name);
        ct_service::write_export(&path, bytes).map_err(|e| e.to_string())?;
        let page = self.app.get().and_then(|a| a.get_webview_window("main"));
        if let Some(page) = page {
            let name = serde_json::Value::from(name);
            page.eval(format!("window.__OPEN_CHECK__.saved.push({name})"))
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// The two reports are there and are what their names say.
    fn reports(&self) -> Result<(), String> {
        let files = std::fs::read_dir(self.folder.join("saved")).map_err(|e| e.to_string())?;
        let paths: Vec<PathBuf> = files.flatten().map(|f| f.path()).collect();
        for (ending, begins) in [("pdf", &b"%PDF-"[..]), ("html", b"<!doctype html>")] {
            let mut of_kind = paths
                .iter()
                .filter(|p| p.extension().is_some_and(|e| e == ending))
                .filter_map(|p| std::fs::read(p).ok());
            if !of_kind.any(|b| b.len() > 10_000 && b.starts_with(begins)) {
                return Err(format!("no whole {ending} report was saved"));
            }
        }
        Ok(())
    }

    fn step(&self, name: &str) {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.folder.join("steps.txt"));
        if let Ok(mut f) = file {
            let _ = writeln!(f, "{name}");
        }
    }

    /// Writes the result, the first one only; the code the program ends with.
    fn result(&self, result: Result<(), String>) -> i32 {
        let (text, code) = match result {
            Ok(()) => ("passed".to_string(), 0),
            Err(why) => (format!("failed: {why}"), 1),
        };
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.folder.join("result.txt"));
        if let Ok(mut f) = file {
            let _ = writeln!(f, "{text}");
        }
        code
    }

    /// Writes the result and closes the running window as a person's Quit does.
    fn close(&self, result: Result<(), String>) {
        let code = self.result(result);
        if let Some(app) = self.app.get() {
            app.exit(code);
        }
    }

    /// Writes the result and ends the program, where no window runs.
    pub fn end(&self, result: Result<(), String>) -> ! {
        std::process::exit(self.result(result))
    }
}

/// The check this run is, if it is one.
pub fn of(app: &tauri::AppHandle) -> Option<OpenCheck> {
    app.try_state::<OpenCheck>().map(|c| c.inner().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_runs_only_when_asked_for() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(OpenCheck::asked(args(&["chaintrail-app"]).into_iter()).is_none());
        assert!(OpenCheck::asked(args(&["app", "/some/file"]).into_iter()).is_none());
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let name = std::ffi::OsString::from_vec(b"/tmp/caf\xe9.json".to_vec());
            assert!(OpenCheck::asked(["app".into(), name].into_iter()).is_none());
        }
        let dir = std::env::temp_dir().join(format!("open-check-{}", std::process::id()));
        let folder = dir.to_string_lossy().into_owned();
        let check = OpenCheck::asked(args(&["app", ARGUMENT, &folder]).into_iter()).unwrap();
        assert!(check.reports().unwrap_err().contains("pdf"));
        check
            .save("a.pdf", &[b"%PDF-".as_slice(), &[0; 10_000]].concat())
            .unwrap();
        assert!(check.reports().unwrap_err().contains("html"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The label file, the stored trace and the script, with the repository's own trace.
    #[test]
    fn the_check_finds_its_label_and_stores_its_trace() {
        let dir = std::env::temp_dir().join(format!("open-check-prepare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let trace =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/fixtures/btc_trace_forward.json");
        std::fs::copy(trace, dir.join(TRACE)).unwrap();
        let args = [ARGUMENT.to_string(), dir.to_string_lossy().into_owned()];
        let check = OpenCheck::asked(args.into_iter()).unwrap();
        let service = AppService::new(check.config()).unwrap();
        let script = check.prepare(&service).unwrap();
        assert!(script.contains("#/case/"));
        let steps = std::fs::read_to_string(dir.join("steps.txt")).unwrap();
        assert!(steps.contains("the label file"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
