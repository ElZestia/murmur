//! Checking for a newer Murmur release: read GitHub's latest release, judge it and remember the answer.
//! Nothing is downloaded or installed; the only action is opening the release page in the browser.

use chrono::{DateTime, Local};
use semver::Version;
use serde::Deserialize;
use std::time::Duration;

/// The latest published, non-draft, non-prerelease release of this repository.
const API_URL: &str = "https://api.github.com/repos/ElZestia/murmur/releases/latest";
/// Release pages are only ever opened under this fixed address, with a tag that passed `parse_release`.
const RELEASE_PAGE: &str = "https://github.com/ElZestia/murmur/releases/tag/";
const TIMEOUT: Duration = Duration::from_secs(10);
/// A real answer is a few dozen kilobytes; anything far larger is not GitHub's release JSON.
const MAX_BYTES: usize = 1_000_000;
/// How often the background check repeats while it is switched on.
pub const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone)]
pub enum Msg {
    Tick,                                  // the startup or 24 hour background check
    Check,                                 // the button, which works even when the automatic check is off
    Done(bool, Result<Latest, String>),    // whether the user asked, and what came back
    OpenRelease,
    ShowAbout,                             // an indicator was clicked
}

/// A release that passed every check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Latest {
    pub version: Version,
    pub tag: String,
}

impl Latest {
    /// The page for this release, built from the checked tag and never from text GitHub sent back.
    pub fn page(&self) -> String {
        format!("{RELEASE_PAGE}{}", self.tag)
    }
}

/// The version this build was made as.
pub fn installed() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml holds a semantic version")
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

/// Reads GitHub's release JSON. Drafts, prereleases and any tag that is not plain `vMAJOR.MINOR.PATCH` are refused.
pub fn parse_release(json: &str) -> Result<Latest, String> {
    let release: Release = serde_json::from_str(json).map_err(|e| format!("GitHub's answer was not a release: {e}"))?;
    if release.draft || release.prerelease {
        return Err("The newest release is a draft or a prerelease, so it is not offered.".into());
    }
    let tag = release.tag_name;
    let number = tag.strip_prefix('v').unwrap_or(&tag);
    let version = Version::parse(number).map_err(|_| "The newest release has a tag that is not a version number.".to_string())?;
    // a stable tag is exactly numbers and dots: no suffix, no build part, and nothing a link could be bent with
    if !version.pre.is_empty() || !version.build.is_empty() || number != version.to_string() {
        return Err("The newest release has a tag that is not a stable version.".into());
    }
    Ok(Latest { version, tag })
}

/// Asks GitHub once. Any failure is returned as a short sentence for the About page.
pub async fn fetch(client: reqwest::Client) -> Result<Latest, String> {
    let ua = format!("murmur/{}", env!("CARGO_PKG_VERSION"));
    let res = client.get(API_URL).header("User-Agent", ua).header("Accept", "application/vnd.github+json").timeout(TIMEOUT).send().await.map_err(|e| format!("Could not reach GitHub: {}", e.without_url()))?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("GitHub answered {status}."));
    }
    let body = res.bytes().await.map_err(|e| format!("Could not read GitHub's answer: {}", e.without_url()))?;
    if body.len() > MAX_BYTES {
        return Err("GitHub's answer was too large to be a release.".into());
    }
    parse_release(&String::from_utf8_lossy(&body))
}

/// What the app knows about updates: the last good answer, when it came, and whether a check is under way.
#[derive(Debug, Clone, Default)]
pub struct Updates {
    pub latest: Option<Latest>,
    pub checked: Option<DateTime<Local>>,
    pub checking: bool,
    pub error: Option<String>, // only from a check the user asked for
}

impl Updates {
    /// Marks a check as started. `false` when one is already running, so checks never overlap.
    pub fn begin(&mut self) -> bool {
        !std::mem::replace(&mut self.checking, true)
    }

    /// Takes in a check's answer. A failure keeps the last good answer; it is shown only when the user asked.
    pub fn finish(&mut self, manual: bool, result: Result<Latest, String>, now: DateTime<Local>) {
        self.checking = false;
        match result {
            Ok(latest) => {
                self.latest = Some(latest);
                self.checked = Some(now);
                self.error = None;
            }
            Err(e) if manual => self.error = Some(e),
            Err(_) => {}
        }
    }

    /// The known release, when it is newer than `installed` by semantic version precedence.
    pub fn newer_than(&self, installed: &Version) -> Option<&Latest> {
        self.latest.as_ref().filter(|l| l.version > *installed)
    }

    pub fn available(&self) -> Option<&Latest> {
        self.newer_than(&installed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(tag: &str, draft: bool, prerelease: bool) -> String {
        format!(r#"{{"tag_name": "{tag}", "draft": {draft}, "prerelease": {prerelease}, "html_url": "https://evil.example/x"}}"#)
    }

    fn latest(v: &str) -> Latest {
        parse_release(&json(&format!("v{v}"), false, false)).unwrap()
    }

    fn now() -> DateTime<Local> {
        Local::now()
    }

    #[test]
    fn a_stable_tag_is_accepted_with_or_without_v() {
        assert_eq!(latest("1.2.3").version, Version::new(1, 2, 3));
        assert_eq!(parse_release(&json("0.4.0", false, false)).unwrap().tag, "0.4.0");
    }

    #[test]
    fn drafts_prereleases_and_unstable_or_malformed_tags_are_refused() {
        assert!(parse_release(&json("v2.0.0", true, false)).is_err());
        assert!(parse_release(&json("v2.0.0", false, true)).is_err());
        for tag in ["v2.0.0-rc.1", "v2.0.0+build5", "latest", "v2", "v1.2", "v01.2.3", "v1.2.3.4", "vv1.2.3", "", "v1.2.3/../x", "v1.2.3 "] {
            assert!(parse_release(&json(tag, false, false)).is_err(), "{tag:?}");
        }
        assert!(parse_release("not json").is_err());
        assert!(parse_release(r#"{"tag_name": "v1.0.0"}"#).is_err(), "a missing draft flag is not trusted");
    }

    #[test]
    fn the_release_page_is_fixed_and_ignores_the_link_in_the_answer() {
        assert_eq!(latest("1.2.3").page(), "https://github.com/ElZestia/murmur/releases/tag/v1.2.3");
    }

    #[test]
    fn only_a_higher_version_counts_as_newer() {
        let mut u = Updates::default();
        let here = Version::new(0, 1, 1);
        assert!(u.newer_than(&here).is_none(), "nothing known yet");
        for (found, newer) in [("0.1.1", false), ("0.1.0", false), ("0.0.9", false), ("0.1.2", true), ("0.2.0", true), ("1.0.0", true), ("0.10.0", true)] {
            u.latest = Some(latest(found));
            assert_eq!(u.newer_than(&here).is_some(), newer, "{found}");
        }
        // precedence is by number, not by text: 0.9.0 is older than 0.10.0
        u.latest = Some(latest("0.9.0"));
        assert!(u.newer_than(&Version::new(0, 10, 0)).is_none());
        // a prerelease build precedes its release
        assert!(Updates { latest: Some(latest("1.0.0")), ..Default::default() }.newer_than(&Version::parse("1.0.0-beta.1").unwrap()).is_some());
    }

    #[test]
    fn this_build_knows_its_own_version() {
        assert_eq!(installed().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn checks_never_overlap() {
        let mut u = Updates::default();
        assert!(u.begin());
        assert!(!u.begin(), "one is already running");
        u.finish(false, Ok(latest("0.2.0")), now());
        assert!(!u.checking && u.begin(), "free again once it ends");
    }

    #[test]
    fn a_background_failure_is_silent_and_keeps_the_last_answer() {
        let mut u = Updates::default();
        u.begin();
        u.finish(false, Ok(latest("0.2.0")), now());
        let at = u.checked;
        u.begin();
        u.finish(false, Err("offline".into()), now());
        assert_eq!((u.error.clone(), u.latest.clone(), u.checked), (None, Some(latest("0.2.0")), at));
    }

    #[test]
    fn a_manual_failure_shows_and_the_next_try_clears_it() {
        let mut u = Updates::default();
        u.begin();
        u.finish(true, Err("offline".into()), now());
        assert_eq!(u.error.as_deref(), Some("offline"));
        assert!(u.latest.is_none() && u.checked.is_none());
        assert!(u.begin(), "the button can be pressed again");
        u.finish(true, Ok(latest("0.2.0")), now());
        assert!(u.error.is_none() && u.checked.is_some());
    }

    /// Asks GitHub for real, so it needs the network and a published release.
    #[tokio::test]
    #[ignore = "needs the network: asks GitHub for the latest release"]
    async fn live_github_has_a_stable_release() {
        let latest = fetch(reqwest::Client::new()).await.expect("GitHub answered with a stable release");
        println!("latest {} -> {}", latest.version, latest.page());
        assert!(latest.page().starts_with(RELEASE_PAGE));
    }
}
