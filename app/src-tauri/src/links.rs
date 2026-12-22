//! Links out of the app open in the person's own browser, never in the app's window (a page of
//! the web inside it would sit under ChainTrail's name with no address bar) and never in a new
//! app window (which some systems do not open at all: the link would do nothing).
//!
//! Only `https` leaves, only when the person presses a link: the address goes to the system's
//! own opener as one argument, with no shell between.

use std::process::{Command, Stdio};

use tauri::Url;

/// What happens to an address the window is asked to go to.
#[derive(Debug, PartialEq, Eq)]
pub enum Target {
    /// The app's own page: shown in the window.
    App,
    /// A page of the web: opened in the system browser.
    Browser,
    /// Anything else goes nowhere.
    Nowhere,
}

/// Where an address belongs. The app's own pages are `tauri://localhost` (macOS, Linux),
/// `http(s)://tauri.localhost` (Windows) and, in a development build, the local dev server.
pub fn target(url: &Url) -> Target {
    let host = url.host_str().unwrap_or_default();
    match url.scheme() {
        "tauri" => Target::App,
        "http" | "https" if host == "tauri.localhost" => Target::App,
        "http" if cfg!(debug_assertions) && host == "localhost" => Target::App,
        "about" | "blob" => Target::App,
        "https" if !host.is_empty() && url.username().is_empty() && url.password().is_none() => {
            Target::Browser
        }
        _ => Target::Nowhere,
    }
}

/// The system's own opener for an address.
fn opener(url: &Url) -> Command {
    #[cfg(target_os = "windows")]
    let mut c = {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(target_os = "macos")]
    let mut c = Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut c = Command::new("xdg-open");
    c.arg(url.as_str())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}

/// Opens a page of the web in the system browser; anything else is left alone. The opener is
/// waited for on a thread of its own, so the window never waits and no finished process stays.
/// A log line never says which address (it can hold one the person looked up).
pub fn open_in_browser(url: &Url) {
    if target(url) != Target::Browser {
        return;
    }
    match opener(url).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => tracing::warn!("a link could not be opened in the browser: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> Target {
        target(&Url::parse(s).unwrap())
    }

    #[test]
    fn the_apps_own_pages_stay_and_the_web_goes_to_the_browser() {
        for own in [
            "tauri://localhost/index.html",
            "http://tauri.localhost/#/settings",
            "https://tauri.localhost/",
            "about:blank",
        ] {
            assert_eq!(at(own), Target::App, "{own}");
        }
        for web in [
            "https://dashboard.alchemy.com/",
            "https://mempool.space/tx/00?x=1&y=2",
            "https://tauri.localhost.example.org/",
        ] {
            assert_eq!(at(web), Target::Browser, "{web}");
        }
    }

    #[test]
    fn nothing_but_https_is_handed_to_the_system() {
        for other in [
            "http://example.org/",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,x",
            "smb://host/share",
            "mailto:a@example.org",
            "https://user:pass@example.org/",
        ] {
            assert_eq!(at(other), Target::Nowhere, "{other}");
        }
    }

    #[test]
    fn the_address_is_one_argument_whatever_it_holds() {
        let url = Url::parse("https://example.org/?a=1&b=$(id);c|d").unwrap();
        let c = opener(&url);
        let last = c.get_args().last().unwrap().to_string_lossy().into_owned();
        assert_eq!(last, url.as_str());
        assert!(!["sh", "cmd", "bash"].contains(&&*c.get_program().to_string_lossy()));
    }
}
