//! "Is there a newer version?" (review 4: the app could not tell its user that a newer
//! release, perhaps a security fix, exists).
//!
//! Asked only when the user asks: Settings' "Check for a newer version" button. Never at
//! start, never on a timer, never while tracing. One request to GitHub's public API for the
//! latest published release of this project; nothing about the user or their lookups is in
//! it, but GitHub sees the address it comes from, so the host is listed under "Who sees your
//! lookups" and in PRIVACY.md. Nothing is downloaded or installed: the answer is a version
//! number and the link to the releases page, which the user opens themselves.

use serde::{Deserialize, Serialize};

use crate::error::{Result, ServiceError};

/// The latest published release (drafts and pre-releases are not returned by this call).
pub const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/OpenChainTrail/Open_ChainTrail/releases/latest";
/// Where a newer version is downloaded from, by the user.
pub const RELEASES_PAGE: &str = "https://github.com/OpenChainTrail/Open_ChainTrail/releases";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateView {
    /// The version running.
    pub current: String,
    /// The latest published version, without a leading "v"; `None` when none is published.
    pub latest: Option<String>,
    /// The day it was published (`YYYY-MM-DD`), when the answer says.
    pub published: Option<String>,
    /// The latest published version is newer than the one running.
    pub newer: bool,
    /// The releases page.
    pub page: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    published_at: Option<String>,
}

/// The version's numbers: "v0.5.0", "0.5.0+run.12" and "0.5.0-rc.1" are all `[0, 5, 0]`.
/// `None` for anything that is not dotted numbers (never guessed at).
pub fn numbers(version: &str) -> Option<Vec<u64>> {
    let v = version.trim();
    let v = v.strip_prefix('v').unwrap_or(v);
    let core = v.split(['+', '-']).next().unwrap_or("");
    let parts: Option<Vec<u64>> = core.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| !p.is_empty() && p.len() <= 4)
}

/// Whether `latest` is a later version than `current`. False when either cannot be read:
/// a tag this version does not understand is never announced as an update.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (numbers(latest), numbers(current)) {
        (Some(mut l), Some(mut c)) => {
            let n = l.len().max(c.len());
            l.resize(n, 0);
            c.resize(n, 0);
            l > c
        }
        _ => false,
    }
}

/// Reads GitHub's answer for the latest release.
pub fn read_latest(body: &str, current: &str) -> Result<UpdateView> {
    let r: Release = serde_json::from_str(body).map_err(|_| {
        ServiceError::unavailable("The answer about the latest version could not be read.")
    })?;
    let tag = r.tag_name.trim();
    if numbers(tag).is_none() {
        return Err(ServiceError::unavailable(
            "The latest release has a version number this version cannot read. Look at the releases page.",
        ));
    }
    Ok(UpdateView {
        current: current.to_string(),
        latest: Some(tag.strip_prefix('v').unwrap_or(tag).to_string()),
        published: r
            .published_at
            .as_deref()
            .and_then(|d| d.get(..10))
            .filter(|d| d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-')
            .map(str::to_string),
        newer: is_newer(tag, current),
        page: RELEASES_PAGE.to_string(),
    })
}

/// No release is published yet: nothing newer, said as such.
pub fn none_published(current: &str) -> UpdateView {
    UpdateView {
        current: current.to_string(),
        latest: None,
        published: None,
        newer: false,
        page: RELEASES_PAGE.to_string(),
    }
}

/// One request, when the user asks.
pub async fn check(current: &str) -> Result<UpdateView> {
    let http = ct_providers::HttpClient::new(ct_providers::HttpConfig {
        timeout: std::time::Duration::from_secs(20),
        ..Default::default()
    })?;
    match http.get_text("GitHub releases", LATEST_RELEASE_URL).await {
        Ok(body) => read_latest(&body, current),
        Err(ct_providers::ProviderError::NotFound(_)) => Ok(none_published(current)),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(is_newer("v0.5.1", "0.5.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("v0.5.0", "0.5.0"));
        assert!(!is_newer("0.4.9", "0.5.0"));
        // A test build of the same version is not older than its release.
        assert!(!is_newer("v0.5.0", "0.5.0+run.41"));
        assert!(is_newer("v0.5.1", "0.5.0+run.41"));
        // Unreadable either way: never announced.
        assert!(!is_newer("latest", "0.5.0"));
        assert!(!is_newer("v2", ""));
        assert!(!is_newer("1.2.x", "0.5.0"));
    }

    #[test]
    fn the_answer_is_read_from_the_tag_and_the_day() {
        let body = r#"{"tag_name":"v0.6.0","name":"ChainTrail 0.6.0","draft":false,
            "prerelease":false,"published_at":"2027-01-04T15:02:11Z","body":"notes"}"#;
        let v = read_latest(body, "0.5.0").unwrap();
        assert_eq!(v.latest.as_deref(), Some("0.6.0"));
        assert_eq!(v.published.as_deref(), Some("2027-01-04"));
        assert!(v.newer);
        assert_eq!(v.page, RELEASES_PAGE);
        assert!(!read_latest(body, "0.6.0").unwrap().newer);
        // Without a day, or with one in another shape, none is shown.
        let v = read_latest(r#"{"tag_name":"0.6.0","published_at":"soon"}"#, "0.5.0").unwrap();
        assert_eq!(v.published, None);
    }

    #[test]
    fn an_answer_that_cannot_be_read_is_an_error_never_no_update() {
        assert!(read_latest("<html>rate limited</html>", "0.5.0").is_err());
        assert!(read_latest(r#"{"message":"Not Found"}"#, "0.5.0").is_err());
        assert!(read_latest(r#"{"tag_name":"nightly"}"#, "0.5.0").is_err());
        let none = none_published("0.5.0");
        assert!(!none.newer && none.latest.is_none());
    }

    /// Live: one request to GitHub. Either a version that reads, or "none published".
    #[tokio::test]
    #[ignore = "network"]
    async fn the_live_answer_reads() {
        let v = check("0.0.1").await.unwrap();
        match &v.latest {
            Some(latest) => assert!(numbers(latest).is_some() && v.newer, "{v:?}"),
            None => assert!(!v.newer),
        }
    }
}
