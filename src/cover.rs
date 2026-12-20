//! Cover and Apple Music link lookup via the iTunes Search API (Discord needs a public image URL).

use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

#[derive(Deserialize)]
struct Response {
    results: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    artist_name: Option<String>,
    collection_name: Option<String>,
    track_name: Option<String>,
    track_view_url: Option<String>,
    artwork_url100: Option<String>,
}

/// What the lookup found for a track. `None` fields mean "not found" (or not looked up yet).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lookup {
    pub cover: Option<String>,
    pub link: Option<String>,
}

/// Searches one storefront for the song. Failures and timeouts count as "nothing found".
pub async fn lookup(client: reqwest::Client, artist: String, album: String, title: String, store: String) -> Lookup {
    let term = format!("{artist} {title}");
    let res = client
        .get("https://itunes.apple.com/search")
        .query(&[("term", term.as_str()), ("entity", "song"), ("limit", "10"), ("country", store.as_str())])
        .timeout(Duration::from_secs(3))
        .send()
        .await;
    let Ok(res) = res else { return Lookup::default() };
    let Ok(body) = res.json::<Response>().await else { return Lookup::default() };
    pick(&body.results, &artist, &album, &title)
}

/// Link from the first song match; cover only from a match whose album also matches when the album is known.
fn pick(items: &[Item], artist: &str, album: &str, title: &str) -> Lookup {
    let (artist, album, title) = (norm(artist), norm(album), norm(title));
    // artists differ in "A & B" vs "A, B" style, so allow containment either way
    let artist_matches = |i: &Item| {
        let a = norm(i.artist_name.as_deref().unwrap_or(""));
        !a.is_empty() && (a.contains(&artist) || artist.contains(&a))
    };
    let song_matches = |i: &Item| artist_matches(i) && norm(i.track_name.as_deref().unwrap_or("")) == title;
    let link = items.iter().find(|i| song_matches(i)).and_then(|i| i.track_view_url.as_deref()).map(strip_uo);
    let cover = items
        .iter()
        .find(|i| {
            song_matches(i)
                && i.artwork_url100.is_some()
                && (album.is_empty() || norm(i.collection_name.as_deref().unwrap_or("")) == album)
        })
        .and_then(|i| i.artwork_url100.as_deref())
        .map(|u| u.replace("100x100bb", "512x512bb"));
    Lookup { cover, link }
}

/// Downloads a cover image for display and colour. Failures and timeouts give `None`, and the reason goes to the Logs window.
pub async fn fetch_bytes(client: reqwest::Client, url: String) -> Option<Vec<u8>> {
    let res = match client.get(&url).timeout(Duration::from_secs(3)).send().await {
        Ok(r) => r,
        Err(e) => {
            crate::logs::push(&format!("Cover download failed: {e}"));
            return None;
        }
    };
    if !res.status().is_success() {
        crate::logs::push(&format!("Cover download answered {}", res.status()));
        return None;
    }
    res.bytes().await.ok().map(|b| b.to_vec())
}

/// Removes the `uo` tracking parameter from an Apple Music link.
fn strip_uo(url: &str) -> String {
    let Some((base, query)) = url.split_once('?') else { return url.to_string() };
    let kept: Vec<&str> = query.split('&').filter(|p| !p.is_empty() && !p.starts_with("uo=")).collect();
    if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    }
}

/// Apple Music storefronts (lowercase ISO 3166 codes). shortcut: taken from the App Store storefront list,
/// which uses the same codes; re-check against Apple's Get All Storefronts response if a store is refused.
pub const STOREFRONTS: &[&str] = &[
    "ae", "af", "ag", "ai", "al", "am", "ao", "ar", "at", "au", "az", "ba",
    "bb", "be", "bf", "bg", "bh", "bj", "bm", "bn", "bo", "br", "bs", "bt",
    "bw", "by", "bz", "ca", "cd", "cg", "ch", "ci", "cl", "cm", "cn", "co",
    "cr", "cv", "cy", "cz", "de", "dk", "dm", "do", "dz", "ec", "ee", "eg",
    "es", "fi", "fj", "fm", "fr", "ga", "gb", "gd", "ge", "gh", "gm", "gr",
    "gt", "gw", "gy", "hk", "hn", "hr", "hu", "id", "ie", "il", "in", "iq",
    "is", "it", "jm", "jo", "jp", "ke", "kg", "kh", "kn", "kr", "kw", "ky",
    "kz", "la", "lb", "lc", "lk", "lr", "lt", "lu", "lv", "ly", "ma", "md",
    "me", "mg", "mk", "ml", "mm", "mn", "mo", "mr", "ms", "mt", "mu", "mv",
    "mw", "mx", "my", "mz", "na", "ne", "ng", "ni", "nl", "no", "np", "nr",
    "nz", "om", "pa", "pe", "pg", "ph", "pk", "pl", "pt", "pw", "py", "qa",
    "ro", "rs", "ru", "rw", "sa", "sb", "sc", "se", "sg", "si", "sk", "sl",
    "sn", "sr", "st", "sv", "sz", "tc", "td", "th", "tj", "tm", "tn", "to",
    "tr", "tt", "tw", "tz", "ua", "ug", "us", "uy", "uz", "vc", "ve", "vg",
    "vn", "vu", "xk", "ye", "za", "zm", "zw",
];

/// Region of this computer as a storefront code, or `None` when it is unknown.
#[cfg(target_os = "macos")]
pub fn system_region() -> Option<String> {
    let out = std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output().ok()?;
    locale_region(String::from_utf8(out.stdout).ok()?.trim())
}

#[cfg(windows)]
pub fn system_region() -> Option<String> {
    use windows::System::UserProfile::GlobalizationPreferences;
    two_letter(&GlobalizationPreferences::HomeGeographicRegion().ok()?.to_string_lossy())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn system_region() -> Option<String> {
    None
}

/// Region code from a locale such as "en_ID" or "en_US@currency=USD" (last part after `_`), or `None` without one.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // used by system_region on macOS and by the tests
pub fn locale_region(locale: &str) -> Option<String> {
    let base = locale.split('@').next()?;
    let parts: Vec<&str> = base.split('_').collect();
    if parts.len() < 2 {
        return None;
    }
    two_letter(parts[parts.len() - 1])
}

/// The store to search: the setting itself, or for "auto" the region when it is a storefront; otherwise "us".
pub fn resolve_store(setting: &str, region: Option<&str>) -> String {
    if setting != "auto" {
        return setting.to_string();
    }
    match region {
        Some(r) if STOREFRONTS.contains(&r) => r.to_string(),
        _ => "us".to_string(),
    }
}

/// Session memory for lookups, keyed by store, artist and title. A failed search is remembered as "nothing found".
#[derive(Default)]
pub struct Cache {
    done: HashMap<String, Lookup>,
    busy: HashSet<String>,
}

fn cache_key(store: &str, artist: &str, title: &str) -> String {
    format!("{store}\u{0}{artist}\u{0}{title}")
}

impl Cache {
    /// True when a search should start now. It is then marked as running, so a repeat is not started.
    pub fn begin(&mut self, store: &str, artist: &str, title: &str) -> bool {
        let key = cache_key(store, artist, title);
        !self.done.contains_key(&key) && self.busy.insert(key)
    }

    pub fn finish(&mut self, store: &str, artist: &str, title: &str, found: Lookup) {
        let key = cache_key(store, artist, title);
        self.busy.remove(&key);
        self.done.insert(key, found);
    }

    pub fn get(&self, store: &str, artist: &str, title: &str) -> Option<&Lookup> {
        self.done.get(&cache_key(store, artist, title))
    }

    /// Forgets the remembered results, e.g. when the store setting changes.
    pub fn clear(&mut self) {
        self.done.clear();
    }
}

fn two_letter(s: &str) -> Option<String> {
    (s.len() == 2 && s.chars().all(|c| c.is_ascii_alphabetic())).then(|| s.to_lowercase())
}

/// Lowercase, drop "(Deluxe)"/"[Remastered]" style parts and " - Single"/" - EP" suffixes.
fn norm(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.to_lowercase().chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let out = out.trim().trim_end_matches(" - single").trim_end_matches(" - ep");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDITION: &str = r#"{"results":[{"artistName":"Billie Eilish","trackName":"Getting Older","collectionName":"Happier Than Ever (Deluxe)","trackViewUrl":"https://music.apple.com/us/album/getting-older/1?i=2&uo=4","artworkUrl100":"https://is1.mzstatic.com/a/100x100bb.jpg"}]}"#;
    const SINGLE: &str = r#"{"results":[{"artistName":"Billie Eilish","trackName":"Getting Older","collectionName":"Getting Older - Single","trackViewUrl":"https://music.apple.com/us/album/getting-older/3?i=4&uo=4","artworkUrl100":"https://is1.mzstatic.com/s/100x100bb.jpg"}]}"#;
    const NO_ALBUM: &str = r#"{"results":[{"artistName":"Someone Else","trackName":"Getting Older","collectionName":"Other","trackViewUrl":"https://music.apple.com/x/1?i=9&uo=4","artworkUrl100":"https://is1.mzstatic.com/x/100x100bb.jpg"},{"artistName":"Billie Eilish","trackName":"Getting Older","collectionName":"Happier Than Ever","trackViewUrl":"https://music.apple.com/us/album/getting-older/1?i=2&uo=4","artworkUrl100":"https://is1.mzstatic.com/a/100x100bb.jpg"}]}"#;
    const OTHER: &str = r#"{"results":[{"artistName":"Other Artist","trackName":"Other Song","collectionName":"Happier Than Ever","trackViewUrl":"https://music.apple.com/x/1?i=9&uo=4","artworkUrl100":"https://is1.mzstatic.com/x/100x100bb.jpg"}]}"#;

    fn results(json: &str) -> Vec<Item> {
        serde_json::from_str::<Response>(json).unwrap().results
    }

    #[test]
    fn normalizes_edition_suffixes() {
        assert_eq!(norm("Happier Than Ever (Deluxe)  [Remastered]"), "happier than ever");
        assert_eq!(norm("Song - Single"), "song");
    }

    #[test]
    fn edition_suffix_still_gives_the_album_cover_and_link() {
        let got = pick(&results(EDITION), "Billie Eilish", "Happier Than Ever", "Getting Older");
        assert_eq!(
            got,
            Lookup {
                cover: Some("https://is1.mzstatic.com/a/512x512bb.jpg".into()),
                link: Some("https://music.apple.com/us/album/getting-older/1?i=2".into()),
            }
        );
    }

    #[test]
    fn song_only_on_a_different_release_gives_link_but_no_cover() {
        let got = pick(&results(SINGLE), "Billie Eilish", "Happier Than Ever", "Getting Older");
        assert_eq!(got.cover, None);
        assert_eq!(got.link.as_deref(), Some("https://music.apple.com/us/album/getting-older/3?i=4"));
    }

    #[test]
    fn missing_album_uses_first_artist_and_song_match() {
        let got = pick(&results(NO_ALBUM), "Billie Eilish", "", "Getting Older");
        assert_eq!(got.cover.as_deref(), Some("https://is1.mzstatic.com/a/512x512bb.jpg"));
        assert_eq!(got.link.as_deref(), Some("https://music.apple.com/us/album/getting-older/1?i=2"));
    }

    #[test]
    fn nothing_matching_gives_no_cover_and_no_link() {
        assert_eq!(pick(&results(OTHER), "Billie Eilish", "Happier Than Ever", "Getting Older"), Lookup::default());
    }

    #[test]
    fn uo_tracking_parameter_is_stripped_and_other_parameters_kept() {
        assert_eq!(strip_uo("https://x/y?i=2&uo=4"), "https://x/y?i=2");
        assert_eq!(strip_uo("https://x/y?uo=4&i=2"), "https://x/y?i=2");
        assert_eq!(strip_uo("https://x/y?uo=4"), "https://x/y");
    }

    #[test]
    fn locale_region_reads_the_region_part() {
        assert_eq!(locale_region("en_ID").as_deref(), Some("id"));
        assert_eq!(locale_region("en_US@currency=USD").as_deref(), Some("us"));
        assert_eq!(locale_region("zh_Hans_CN").as_deref(), Some("cn"));
        assert_eq!(locale_region("en"), None);
    }

    #[test]
    fn store_follows_region_and_falls_back_to_us() {
        assert_eq!(resolve_store("auto", Some("id")), "id");
        assert_eq!(resolve_store("auto", Some("zz")), "us");
        assert_eq!(resolve_store("auto", None), "us");
        assert_eq!(resolve_store("jp", Some("id")), "jp", "an explicit store wins over the region");
    }

    #[test]
    fn storefront_list_has_the_app_store_codes() {
        assert_eq!(STOREFRONTS.len(), 175);
        assert!(STOREFRONTS.contains(&"id") && STOREFRONTS.contains(&"us"));
    }

    #[test]
    fn repeat_play_is_not_searched_again() {
        let mut c = Cache::default();
        assert!(c.begin("id", "Billie Eilish", "Getting Older"));
        assert!(!c.begin("id", "Billie Eilish", "Getting Older"), "search already running");
        c.finish("id", "Billie Eilish", "Getting Older", Lookup { cover: None, link: Some("x".into()) });
        assert!(!c.begin("id", "Billie Eilish", "Getting Older"), "result already known");
        assert_eq!(c.get("id", "Billie Eilish", "Getting Older").unwrap().link.as_deref(), Some("x"));
    }

    #[test]
    fn nothing_found_is_remembered() {
        let mut c = Cache::default();
        assert!(c.begin("us", "Someone", "Song"));
        c.finish("us", "Someone", "Song", Lookup::default());
        assert!(!c.begin("us", "Someone", "Song"));
        assert_eq!(c.get("us", "Someone", "Song"), Some(&Lookup::default()));
    }

    #[test]
    fn store_change_searches_again() {
        let mut c = Cache::default();
        assert!(c.begin("id", "Billie Eilish", "Getting Older"));
        c.finish("id", "Billie Eilish", "Getting Older", Lookup::default());
        c.clear();
        assert!(c.get("id", "Billie Eilish", "Getting Older").is_none());
        assert!(c.begin("id", "Billie Eilish", "Getting Older"));
        assert!(c.begin("jp", "Billie Eilish", "Getting Older"), "another store is a separate search");
    }

    #[test]
    #[ignore = "reads this computer's language settings"]
    fn live_system_region() {
        let r = system_region();
        println!("system region: {r:?}");
        assert_eq!(r.as_deref(), Some("id"), "expected this Mac (en_ID) to resolve to id");
    }

    #[tokio::test]
    #[ignore = "hits the live iTunes API"]
    async fn live_lookup() {
        let got = lookup(reqwest::Client::new(), "Billie Eilish".into(), "Happier Than Ever".into(), "Getting Older".into(), "id".into()).await;
        println!("{got:?}");
        assert!(got.link.unwrap().contains("music.apple.com/id/"));
    }
}
