//! "Is there a newer version?" (before: the app could not tell its user that a newer
//! release, perhaps a security fix, exists).
//!
//! Asked only when the user asks: Settings' "Check for a newer version" button. Never at
//! start, never on a timer, never while tracing. One request to GitHub's public API for the
//! list of this project's releases; nothing about the user or their lookups is in it, but
//! GitHub sees the address it comes from, so the host is listed under "Who sees your lookups"
//! and in PRIVACY.md. Nothing is downloaded or installed: the answer is a version number and
//! the link to the releases page, which the user opens themselves.
//!
//! The list, not GitHub's "latest release": that call leaves out pre-releases, and the release
//! workflow marks every release one (ADR-0034), so it never found any. Of the list, the newest
//! published release counts, pre-release or not, and the answer says when it is one.

use serde::{Deserialize, Serialize};

use crate::error::{Result, ServiceError};

/// This project's releases, newest first. A draft is never published (and GitHub shows drafts
/// only to the project's own accounts); 30, newest first, is far more than this project makes
/// between two versions.
pub const RELEASES_URL: &str =
    "https://api.github.com/repos/OpenChainTrail/Open_ChainTrail/releases?per_page=30";
/// The release that holds the label file (ADR-0130). It is no version, and passed over.
const LABEL_FILE_TAG: &str = "labels";
/// Where a newer version is downloaded from, by the user.
pub const RELEASES_PAGE: &str = "https://github.com/OpenChainTrail/Open_ChainTrail/releases";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateView {
    /// The version running.
    pub current: String,
    /// The newest published version, without a leading "v"; `None` when none is published.
    pub latest: Option<String>,
    /// The day it was published (`YYYY-MM-DD`), when the answer says.
    pub published: Option<String>,
    /// The releases page marks the newest published version a pre-release (every release so
    /// far: ADR-0034 keeps them so until the installers are signed).
    pub prerelease: bool,
    /// The newest published version is newer than the one running.
    pub newer: bool,
    /// The releases page.
    pub page: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
}

/// The version's numbers: "v0.3.0", "0.3.0+run.12" and "0.3.0-rc.1" are all `[0, 3, 0]`.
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
        (Some(l), Some(c)) => compare(&l, &c).is_gt(),
        _ => false,
    }
}

/// Reads GitHub's list of releases: the newest published one, by its version number (a
/// release of an older line published later is not the newest), pre-releases included.
/// Drafts and releases without a publication time are not published; a tag this version
/// cannot read is passed over, never guessed at. An empty list is "none published".
pub fn read_releases(body: &str, current: &str) -> Result<UpdateView> {
    let list: Vec<Release> = serde_json::from_str(body).map_err(|_| {
        ServiceError::unavailable("The answer about the latest version could not be read.")
    })?;
    let published: Vec<&Release> = list
        .iter()
        .filter(|r| !r.draft && r.published_at.is_some() && r.tag_name.trim() != LABEL_FILE_TAG)
        .collect();
    let newest = published
        .iter()
        .filter_map(|r| numbers(r.tag_name.trim()).map(|n| (n, *r)))
        .max_by(|(a, _), (b, _)| compare(a, b));
    let Some((_, r)) = newest else {
        if published.is_empty() {
            return Ok(none_published(current));
        }
        return Err(ServiceError::unavailable(
            "The latest release has a version number this version cannot read. Look at the releases page.",
        ));
    };
    let tag = r.tag_name.trim();
    Ok(UpdateView {
        current: current.to_string(),
        latest: Some(tag.strip_prefix('v').unwrap_or(tag).to_string()),
        published: r
            .published_at
            .as_deref()
            .and_then(|d| d.get(..10))
            .filter(|d| d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-')
            .map(str::to_string),
        prerelease: r.prerelease,
        newer: is_newer(tag, current),
        page: RELEASES_PAGE.to_string(),
    })
}

/// Two versions' numbers in order, the shorter padded with zeros ("1.0" and "1.0.0" equal).
fn compare(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let n = a.len().max(b.len());
    let at = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    (0..n)
        .map(|i| at(a, i).cmp(&at(b, i)))
        .find(|o| o.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// No release is published yet: nothing newer, said as such.
pub fn none_published(current: &str) -> UpdateView {
    UpdateView {
        current: current.to_string(),
        latest: None,
        published: None,
        prerelease: false,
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
    match http.get_text("GitHub releases", RELEASES_URL).await {
        Ok(body) => read_releases(&body, current),
        // The list is empty, never missing, while the project exists: not "none published".
        Err(ct_providers::ProviderError::NotFound(_)) => Err(ServiceError::unavailable(
            "GitHub did not find this project's releases. Look at the releases page.",
        )),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(is_newer("v0.3.1", "0.3.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("v0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.9", "0.3.0"));
        // A test build of the same version is not older than its release.
        assert!(!is_newer("v0.3.0", "0.3.0+run.41"));
        assert!(is_newer("v0.3.1", "0.3.0+run.41"));
        // Unreadable either way: never announced.
        assert!(!is_newer("latest", "0.3.0"));
        assert!(!is_newer("v2", ""));
        assert!(!is_newer("1.2.x", "0.3.0"));
    }

    /// GitHub's list as the release workflow leaves it: v0.3.0, v0.2.0 and v0.1.0, every one
    /// marked pre-release (ADR-0034), newest first. Written in the shape of GitHub's documented
    /// answer, not recorded (the tests make no request); its days are the CHANGELOG's.
    const RELEASES: &str = include_str!("../tests/fixtures/github/releases.json");

    /// One release in GitHub's shape.
    fn release(tag: &str, draft: bool, prerelease: bool, published: Option<&str>) -> String {
        serde_json::json!({
            "tag_name": tag, "name": format!("OpenChainTrail {tag}"), "draft": draft,
            "prerelease": prerelease, "created_at": "2027-01-04T09:00:00Z",
            "published_at": published, "assets": [], "body": "notes"
        })
        .to_string()
    }

    fn list(items: &[String]) -> String {
        format!("[{}]", items.join(","))
    }

    #[test]
    fn the_newest_release_is_found_when_every_one_is_a_pre_release() {
        // The "latest release" call answered 404 to this list: the check said "none published".
        let v = read_releases(RELEASES, "0.2.0").unwrap();
        assert_eq!(v.latest.as_deref(), Some("0.3.0"));
        assert_eq!(v.published.as_deref(), Some("2026-12-13"));
        assert!(v.prerelease && v.newer);
        assert_eq!(v.page, RELEASES_PAGE);
        let v = read_releases(RELEASES, "0.3.0").unwrap();
        assert!(!v.newer && v.prerelease);
        assert!(!read_releases(RELEASES, "0.3.0+run.41").unwrap().newer);
        assert!(read_releases(RELEASES, "0.1.0").unwrap().newer);
        // Only the list is asked for, pre-releases included.
        assert!(RELEASES_URL.ends_with("/releases?per_page=30"));
    }

    #[test]
    fn the_newest_is_the_highest_published_version() {
        let day = Some("2027-01-04T15:02:11Z");
        // A full release is named as one.
        let v = read_releases(&list(&[release("v0.4.0", false, false, day)]), "0.3.0").unwrap();
        assert_eq!(v.latest.as_deref(), Some("0.4.0"));
        assert_eq!(v.published.as_deref(), Some("2027-01-04"));
        assert!(v.newer && !v.prerelease);
        // A draft is not published, even with a newer number (GitHub lists drafts to the
        // project's own accounts only); neither is a release without a publication time.
        let body = list(&[
            release("v0.7.0", true, true, None),
            release("v0.4.1", false, true, None),
            release("v0.4.0", false, true, day),
        ]);
        let v = read_releases(&body, "0.3.0").unwrap();
        assert_eq!(v.latest.as_deref(), Some("0.4.0"));
        assert!(v.prerelease);
        // A fix to an older line published after the newest does not hide it.
        let body = list(&[
            release("v0.2.1", false, false, day),
            release("v0.3.0", false, true, Some("2026-12-13T18:40:02Z")),
        ]);
        let v = read_releases(&body, "0.2.1").unwrap();
        assert_eq!(v.latest.as_deref(), Some("0.3.0"));
        assert!(v.newer && v.prerelease);
        // A tag this version cannot read is passed over, never announced.
        let body = list(&[
            release("nightly", false, true, day),
            release("v0.3.0", false, true, day),
        ]);
        assert_eq!(
            read_releases(&body, "0.3.0").unwrap().latest.as_deref(),
            Some("0.3.0")
        );
        // The label file's release is no version (ADR-0130): passed over, and not "a version
        // this one cannot read" where it is the only one published.
        let labels = release("labels", false, true, day);
        let body = list(&[labels.clone(), release("v0.3.0", false, true, day)]);
        let v = read_releases(&body, "0.2.0").unwrap();
        assert_eq!(v.latest.as_deref(), Some("0.3.0"));
        assert_eq!(
            read_releases(&list(&[labels]), "0.3.0").unwrap(),
            none_published("0.3.0")
        );
        // Without a day, or with one in another shape, none is shown.
        let v = read_releases(
            &list(&[release("0.4.0", false, true, Some("soon"))]),
            "0.3.0",
        );
        assert_eq!(v.unwrap().published, None);
    }

    #[test]
    fn an_answer_that_cannot_be_read_is_an_error_never_no_update() {
        assert!(read_releases("<html>rate limited</html>", "0.3.0").is_err());
        assert!(read_releases(r#"{"message":"Not Found"}"#, "0.3.0").is_err());
        // One release, not a list (the shape of the call no longer made).
        assert!(read_releases(&release("v0.4.0", false, false, Some("x")), "0.3.0").is_err());
        // Published releases, none with a tag this version can read.
        let body = list(&[release(
            "nightly",
            false,
            false,
            Some("2027-01-04T15:02:11Z"),
        )]);
        assert!(read_releases(&body, "0.3.0").is_err());
        // Nothing published at all is said as such.
        for body in [
            "[]".to_string(),
            list(&[release("v0.4.0", true, true, None)]),
        ] {
            let none = read_releases(&body, "0.3.0").unwrap();
            assert_eq!(none, none_published("0.3.0"));
            assert!(!none.newer && none.latest.is_none() && !none.prerelease);
        }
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
