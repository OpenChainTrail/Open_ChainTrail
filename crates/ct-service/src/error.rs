use serde::Serialize;

/// An error the UI can show: a kind for styling and a plain-language message.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct ServiceError {
    pub kind: ErrorKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// The user typed something invalid.
    InvalidInput,
    NotFound,
    /// A data source is down or rate limiting; retrying later may help.
    Unavailable,
    /// The user stopped the work.
    Cancelled,
    /// The data source needs an API key the user has not saved (Ethereum: a free Alchemy
    /// key, added in Settings).
    KeyRequired,
    /// What the user changed was changed elsewhere since they opened it (another window):
    /// nothing was written.
    Conflict,
    Internal,
}

impl ServiceError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        ServiceError {
            kind,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidInput, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Internal, message)
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Unavailable, message)
    }
}

/// At most this many characters of a parser's own words reach the user. serde copies the value
/// it could not read into its message: one wrong-typed field of 20 MiB in a case file made an
/// error of 20 MiB, and the page froze printing it.
pub const REASON_MAX_CHARS: usize = 200;

/// `reason` (a parser's or another library's message) cut to [`REASON_MAX_CHARS`] characters:
/// its start and its end, where serde names the line and column, with " … " between them.
pub fn short_reason(reason: impl std::fmt::Display) -> String {
    let s = reason.to_string();
    let n = s.chars().count();
    if n <= REASON_MAX_CHARS {
        return s;
    }
    const TAIL: usize = 48;
    let head: String = s.chars().take(REASON_MAX_CHARS - TAIL - 3).collect();
    let tail: String = s.chars().skip(n - TAIL).collect();
    format!("{head} … {tail}")
}

impl From<ct_providers::ProviderError> for ServiceError {
    fn from(e: ct_providers::ProviderError) -> Self {
        use ct_providers::ProviderError as P;
        let kind = match &e {
            P::InvalidInput(_) => ErrorKind::InvalidInput,
            P::NotFound(_) => ErrorKind::NotFound,
            P::RateLimited(_)
            | P::DayUsedUp(_)
            | P::Unavailable { .. }
            | P::NoneAnswered(_)
            | P::NotHeld { .. }
            | P::BeforeBackup(_)
            | P::BadResponse { .. } => ErrorKind::Unavailable,
            P::Rejected { .. } | P::Unsupported(_) => ErrorKind::Internal,
            P::Cancelled => ErrorKind::Cancelled,
            P::KeyRequired(_) => ErrorKind::KeyRequired,
        };
        let message = match &e {
            P::NotFound(_) => "Not found on the blockchain (check for a typo).".to_string(),
            _ => e.to_string(),
        };
        ServiceError { kind, message }
    }
}

/// A file as a message names it: its name with the folder it is in (`<case id>/case.json`),
/// never the whole path. A full path holds the name of the person's account on the computer
/// (`/home/<name>/…`, `C:\\Users\\<name>\\…`), and a message is copied into reports of a
/// problem, the log and screenshots.
pub fn short_path(path: &std::path::Path) -> String {
    let name = |p: &std::path::Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    match (path.parent().and_then(name), name(path)) {
        (Some(folder), Some(file)) => format!("{folder}/{file}"),
        (None, Some(file)) => file,
        _ => "the file".to_string(),
    }
}

/// A folder or file the person may want to find, as shown to them: the part that is their home
/// folder, which holds the name of their account, as `~` (`%USERPROFILE%` on Windows, which its
/// file manager opens as typed). A path outside the home folder is shown whole.
pub fn home_path(path: &std::path::Path) -> String {
    let (variable, sign) = if cfg!(windows) {
        ("USERPROFILE", "%USERPROFILE%")
    } else {
        ("HOME", "~")
    };
    let home = std::env::var_os(variable).map(std::path::PathBuf::from);
    under_home(path, home.as_deref(), sign)
}

/// `path` with `home` written as `sign`, where it is in `home`.
fn under_home(path: &std::path::Path, home: Option<&std::path::Path>, sign: &str) -> String {
    let inside = home
        // `/` alone names nobody, and everything is in it.
        .filter(|h| h.is_absolute() && h.file_name().is_some())
        .and_then(|h| path.strip_prefix(h).ok());
    match inside {
        Some(rest) if rest.as_os_str().is_empty() => sign.to_string(),
        Some(rest) => std::path::Path::new(sign).join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

/// The file's own name alone.
pub fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "the file".to_string())
}

impl From<ct_core::AddressError> for ServiceError {
    /// In plain words first; the parser's own reason ("bech32: decoding segwit address
    /// failed") follows in brackets for whoever can use it.
    fn from(e: ct_core::AddressError) -> Self {
        use ct_core::AddressError as A;
        Self::invalid(match &e {
            A::Empty => "No address was given.".to_string(),
            A::Invalid { chain, reason } => format!(
                "This is not a valid {chain} address. Check that you copied all of it, with nothing added or cut off, and that it is an address of this blockchain. (Detail: {reason}.)"
            ),
        })
    }
}

impl From<ct_labels::LabelError> for ServiceError {
    fn from(e: ct_labels::LabelError) -> Self {
        if let ct_labels::LabelError::Io { path, source } = &e {
            let name = file_name(std::path::Path::new(path));
            return Self::internal(format!("{name}: {source}"));
        }
        Self::internal(e.to_string())
    }
}

impl From<ct_store::StoreError> for ServiceError {
    fn from(e: ct_store::StoreError) -> Self {
        Self::internal(format!("local cache: {e}"))
    }
}

impl From<std::io::Error> for ServiceError {
    fn from(e: std::io::Error) -> Self {
        Self::internal(io_text(&e))
    }
}

/// What a file error means, in words a person can act on, never the system's number.
fn io_text(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => "a file or folder OpenChainTrail needs is not there".into(),
        K::PermissionDenied => {
            "this computer does not let OpenChainTrail read or write one of its files; check the folder's permissions".into()
        }
        K::StorageFull => "the disk is full: free some space and try again".into(),
        _ => {
            let text = e.to_string();
            text.split(" (os error")
                .next()
                .unwrap_or_default()
                .to_string()
        }
    }
}

pub type Result<T, E = ServiceError> = std::result::Result<T, E>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_error_is_said_in_words_without_the_systems_number() {
        for n in [1, 2, 13, 28, 5] {
            let said = ServiceError::from(std::io::Error::from_raw_os_error(n)).message;
            assert!(!said.contains("os error") && !said.is_empty(), "{said}");
        }
    }

    #[test]
    fn a_message_names_a_file_without_the_folders_above_it() {
        let p = std::path::Path::new("/home/someone/.local/share/chaintrail/cases/c-12/case.json");
        assert_eq!(short_path(p), "c-12/case.json");
        assert_eq!(file_name(p), "case.json");
        assert_eq!(short_path(std::path::Path::new("case.json")), "case.json");
        assert_eq!(short_path(std::path::Path::new("/")), "the file");
        let e: ServiceError = ct_labels::LabelError::Io {
            path: "/home/someone/labels/user.toml".to_string(),
            source: std::io::Error::other("denied"),
        }
        .into();
        assert_eq!(e.message, "user.toml: denied");
        assert!(!e.message.contains("someone"));
    }

    #[cfg(unix)]
    #[test]
    fn a_shown_folder_has_its_home_part_shortened() {
        use std::path::Path;
        let shown =
            |path: &str, home: Option<&str>| under_home(Path::new(path), home.map(Path::new), "~");
        let home = Some("/home/someone");
        assert_eq!(
            shown("/home/someone/.local/share/chaintrail/cases", home),
            "~/.local/share/chaintrail/cases"
        );
        assert_eq!(shown("/home/someone", home), "~");
        assert_eq!(shown("/home/someone/x", Some("/home/someone/")), "~/x");
        // Another account's folder that only begins alike, and folders outside.
        assert_eq!(shown("/home/someone2/x", home), "/home/someone2/x");
        assert_eq!(shown("/srv/cases", home), "/srv/cases");
        // No home folder, or one that names nobody.
        for none in [None, Some(""), Some("/")] {
            assert_eq!(shown("/srv/cases", none), "/srv/cases");
        }
    }

    #[test]
    fn a_reason_is_cut_to_its_start_and_end() {
        assert_eq!(
            short_reason("expected u32 at line 1 column 9"),
            "expected u32 at line 1 column 9"
        );
        let long = format!(
            "invalid type: string \"{}\", expected u32 at line 1 column 1048711",
            "é".repeat(1 << 20)
        );
        let r = short_reason(&long);
        assert_eq!(r.chars().count(), REASON_MAX_CHARS);
        assert!(r.starts_with("invalid type: string \"ééé"), "{r}");
        assert!(r.contains(" … "));
        assert!(r.ends_with("expected u32 at line 1 column 1048711"), "{r}");
        // Exactly at the limit: kept whole.
        let at = "x".repeat(REASON_MAX_CHARS);
        assert_eq!(short_reason(&at), at);
    }
}
