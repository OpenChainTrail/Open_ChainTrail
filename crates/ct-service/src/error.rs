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
            P::RateLimited(_) | P::Unavailable { .. } | P::BadResponse { .. } => {
                ErrorKind::Unavailable
            }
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

impl From<ct_core::AddressError> for ServiceError {
    /// In plain words first; the parser's own reason ("bech32: decoding segwit address
    /// failed") follows in brackets for whoever can use it (review 4).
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
        Self::internal(e.to_string())
    }
}

pub type Result<T, E = ServiceError> = std::result::Result<T, E>;

#[cfg(test)]
mod tests {
    use super::*;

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
