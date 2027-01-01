#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    /// The caller passed something malformed (bad txid, wrong-chain address).
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The source does not know the requested object.
    #[error("not found: {0}")]
    NotFound(String),
    /// Rejected by the source as a bad request (non-retryable).
    #[error("request rejected by {source_name}: HTTP {status}: {body}")]
    Rejected {
        source_name: String,
        status: u16,
        body: String,
    },
    /// Still rate limited after retries.
    #[error("rate limited by {0}; try again later or use your own node")]
    RateLimited(String),
    /// The source answers no more requests today: the key's (or the computer's) allowance for
    /// the day is used up. Asking again in a minute gives the same.
    #[error(
        "{0} has answered all the requests it allows in one day for this key. It should answer again after 00:00 UTC; what was read until now is kept"
    )]
    DayUsedUp(String),
    /// Network failure or server error after retries.
    #[error("{source_name} unavailable: {detail}")]
    Unavailable { source_name: String, detail: String },
    /// Every Bitcoin source failed for the moment: what each one did, in plain words.
    #[error("Bitcoin's sources are not answering right now. Try again in a minute. (Detail: {0}.)")]
    NoneAnswered(String),
    /// The source answered, but does not hold what was asked (a pruned node without an old
    /// receipt): asking it again later gives the same.
    #[error("{source_name} unavailable: {detail}")]
    NotHeld { source_name: String, detail: String },
    /// The source that stands in was asked because the first one failed, and does not hold
    /// payments this old: says both (ADR-0193).
    #[error("{0}")]
    BeforeBackup(String),
    /// The response did not have the expected shape.
    #[error("unexpected response from {source_name}: {detail}")]
    BadResponse { source_name: String, detail: String },
    #[error("feature not supported by {0}")]
    Unsupported(String),
    /// The source needs an API key the user has not saved (Alchemy, for Ethereum).
    #[error("{0}")]
    KeyRequired(String),
    /// The caller stopped the work (e.g. the user pressed Stop during a trace).
    #[error("stopped by the user")]
    Cancelled,
}

impl ProviderError {
    /// The same error with `f` applied to every text it carries: how a caller that holds a
    /// secret takes it out of an error, whichever kind it is (a new kind does not compile here
    /// until its texts are named).
    pub fn map_text(self, f: impl Fn(String) -> String) -> Self {
        use ProviderError as P;
        match self {
            P::InvalidInput(t) => P::InvalidInput(f(t)),
            P::NotFound(t) => P::NotFound(f(t)),
            P::Rejected {
                source_name,
                status,
                body,
            } => P::Rejected {
                source_name: f(source_name),
                status,
                body: f(body),
            },
            P::RateLimited(t) => P::RateLimited(f(t)),
            P::DayUsedUp(t) => P::DayUsedUp(f(t)),
            P::Unavailable {
                source_name,
                detail,
            } => P::Unavailable {
                source_name: f(source_name),
                detail: f(detail),
            },
            P::NoneAnswered(t) => P::NoneAnswered(f(t)),
            P::NotHeld {
                source_name,
                detail,
            } => P::NotHeld {
                source_name: f(source_name),
                detail: f(detail),
            },
            P::BeforeBackup(t) => P::BeforeBackup(f(t)),
            P::BadResponse {
                source_name,
                detail,
            } => P::BadResponse {
                source_name: f(source_name),
                detail: f(detail),
            },
            P::Unsupported(t) => P::Unsupported(f(t)),
            P::KeyRequired(t) => P::KeyRequired(f(t)),
            P::Cancelled => P::Cancelled,
        }
    }

    /// Whether the same request may be answered a little later: the source refused for the
    /// moment (too many requests), or gave no answer (a network or server error).
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            ProviderError::RateLimited(_)
                | ProviderError::Unavailable { .. }
                | ProviderError::NoneAnswered(_)
        )
    }

    /// Whether the request never left this computer: the proxy in Settings cannot be used. Asking
    /// again gives the same until that is put right.
    pub fn never_sent(&self) -> bool {
        matches!(self, ProviderError::Unavailable { detail, .. } if detail.starts_with("nothing was sent"))
    }

    /// Where every source failed, how much this failure says of why, against another's: that a source
    /// does not offer a call or does not hold what was asked says less than a real failure, and a
    /// day's allowance used up (with the hour it is new) says most of those. An answer such as "not
    /// found" says more than any failure, and a refused key more than the rest.
    pub(crate) fn tells(&self) -> u8 {
        match self {
            ProviderError::Unsupported(_) => 0,
            ProviderError::NotHeld { .. } => 1,
            ProviderError::DayUsedUp(_) | ProviderError::BeforeBackup(_) => 3,
            // The person can put this right, whatever a source that stands in says.
            ProviderError::Rejected { status: 401, .. } => 4,
            e if e.should_fall_back() => 2,
            _ => 5,
        }
    }

    /// Whether another provider might succeed where this one failed.
    pub fn should_fall_back(&self) -> bool {
        matches!(
            self,
            ProviderError::RateLimited(_)
                | ProviderError::DayUsedUp(_)
                | ProviderError::Unavailable { .. }
                | ProviderError::NoneAnswered(_)
                | ProviderError::NotHeld { .. }
                | ProviderError::BeforeBackup(_)
                | ProviderError::BadResponse { .. }
                | ProviderError::Unsupported(_)
                // Blocked (bot protection, region): another source may still answer.
                | ProviderError::Rejected {
                    status: 401 | 403 | 451,
                    ..
                }
        )
    }
}

pub type Result<T, E = ProviderError> = std::result::Result<T, E>;
