//! Settings model, validation and JSON storage.

use crate::manual::Manual;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Line {
    Title,
    Artist,
    Album,
    TitleArtist,
    ArtistAlbum,
    Service, // the app or site name, for any source
    Nothing,
}

/// When the custom status shows: in place of what is playing, or only while nothing plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CustomWhen {
    Instead,
    WhenIdle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Listen {
    First,
    Second,
    App,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paused {
    Clear,
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placeholder {
    AppIcon,
    NoPicture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Detail {
    Full,
    ServiceOnly, // only the name of the app or site; no title, cover, link or buttons
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)] // a file saved by an older version still loads; missing fields get the defaults
pub struct Settings {
    pub lines: [Line; 3],
    pub listen: Listen,
    pub by_prefix: bool,
    pub on_prefix: bool,
    pub progress_bar: bool,
    pub paused: Paused,
    pub song_link: bool,
    pub play_button: bool,
    pub ignore_desktop: bool, // only the browser is shown; the Apple Music desktop app is not read
    pub disabled_sites: Vec<String>, // keys from `browser::SITES` that are not shown
    pub button_text: String,
    pub button_url: String,
    pub store: String, // "auto" = the computer's region, otherwise a storefront code such as "id"
    pub placeholder: Placeholder,
    pub detail: Detail,
    pub custom_when: CustomWhen,
    pub manual: Manual, // the saved custom statuses
    pub browser_token: String, // shared with the browser extension; made on first launch
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lines: [Line::Title, Line::Artist, Line::Album],
            listen: Listen::Second,
            by_prefix: true,
            on_prefix: true,
            progress_bar: true,
            paused: Paused::Keep,
            song_link: true,
            play_button: true,
            ignore_desktop: false,
            disabled_sites: Vec::new(),
            button_text: String::new(),
            button_url: String::new(),
            store: "auto".into(),
            placeholder: Placeholder::AppIcon,
            detail: Detail::Full,
            custom_when: CustomWhen::Instead,
            manual: Manual::default(),
            browser_token: String::new(),
        }
    }
}

/// One change from the Settings window.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Line(usize, Line),
    Listen(Listen),
    By(bool),
    On(bool),
    Progress(bool),
    Paused(Paused),
    SongLink(bool),
    PlayButton(bool),
    IgnoreDesktop(bool),
    Site(&'static str, bool), // a site key and whether it is shown
    ButtonText(String),
    ButtonUrl(String),
    Store(String),
    Placeholder(Placeholder),
    Detail(Detail),
    CustomWhen(CustomWhen),
}

pub fn apply(s: &mut Settings, edit: Edit) {
    match edit {
        Edit::Line(i, line) => s.lines[i] = line,
        Edit::Listen(v) => s.listen = v,
        Edit::By(v) => s.by_prefix = v,
        Edit::On(v) => s.on_prefix = v,
        Edit::Progress(v) => s.progress_bar = v,
        Edit::Paused(v) => s.paused = v,
        Edit::SongLink(v) => s.song_link = v,
        Edit::PlayButton(v) => s.play_button = v,
        Edit::IgnoreDesktop(v) => s.ignore_desktop = v,
        Edit::Site(key, shown) => {
            s.disabled_sites.retain(|k| k != key);
            if !shown {
                s.disabled_sites.push(key.to_string());
            }
        }
        Edit::ButtonText(v) => s.button_text = v,
        Edit::ButtonUrl(v) => s.button_url = v,
        Edit::Store(v) => s.store = v,
        Edit::Placeholder(v) => s.placeholder = v,
        Edit::Detail(v) => s.detail = v,
        Edit::CustomWhen(v) => s.custom_when = v,
    }
}

/// Discord accepts a custom button with 1 to 32 characters of text and an https link.
pub fn button_ok(text: &str, url: &str) -> bool {
    (1..=32).contains(&text.chars().count()) && url.starts_with("https://")
}

/// Whether a source name matches the search box: any part of it, ignoring case. An empty search matches all.
pub fn matches_search(name: &str, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || name.to_lowercase().contains(&q)
}

/// Line choices: the first line has no "Nothing".
pub fn line_choices(index: usize) -> Vec<Line> {
    let mut v = vec![Line::Title, Line::Artist, Line::Album, Line::TitleArtist, Line::ArtistAlbum, Line::Service];
    if index > 0 {
        v.push(Line::Nothing);
    }
    v
}

pub fn line_label(line: Line) -> &'static str {
    match line {
        Line::Title => "Title",
        Line::Artist => "Artist or channel",
        Line::Album => "Album or series",
        Line::TitleArtist => "Title and artist or channel",
        Line::Service => "App or site name",
        Line::ArtistAlbum => "Artist and album",
        Line::Nothing => "Nothing",
    }
}

/// The "After the type" option with what it would show now. An empty line reads as the app name.
pub fn listen_label(listen: Listen, lines: &[String; 3], app: &str) -> String {
    let shown = |i: usize| if lines[i].is_empty() { app } else { lines[i].as_str() };
    match listen {
        Listen::First => format!("First line ({})", shown(0)),
        Listen::Second => format!("Second line ({})", shown(1)),
        Listen::App => format!("App name ({app})"),
    }
}

/// Whether "by" and "on" can apply, and why a prefix is skipped when it cannot.
pub struct Prefixes {
    pub by: bool,
    pub on: bool,
    pub note: Option<String>,
}

pub fn prefixes(s: &Settings, artist: &str, album: &str, verb: &str) -> Prefixes {
    let listen_idx = match s.listen {
        Listen::First => Some(0),
        Listen::Second => Some(1),
        Listen::App => None,
    };
    // a prefix never goes on the first line, nor on the line Discord repeats after "Listening to"
    let usable = |kind: Line| (1..3).any(|i| s.lines[i] == kind && Some(i) != listen_idx);
    let blocked = |kind: Line| (1..3).any(|i| s.lines[i] == kind && Some(i) == listen_idx);
    let note = if blocked(Line::Artist) {
        Some(format!("After the type, this would read \"{verb} by {artist}\", so \"by\" is skipped."))
    } else if blocked(Line::Album) {
        Some(format!("After the type, this would read \"{verb} on {album}\", so \"on\" is skipped."))
    } else {
        None
    };
    Prefixes { by: usable(Line::Artist), on: usable(Line::Album), note }
}

/// Settings file: ~/Library/Application Support on macOS, ~/.config elsewhere, %APPDATA% on Windows.
pub fn default_path() -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        home.join(if cfg!(target_os = "macos") { "Library/Application Support" } else { ".config" })
    };
    // shortcut: moves the pre-rename folder once; delete this after a few releases.
    let old = dir.join("now-playing-presence");
    if old.exists() && !dir.join("murmur").exists() {
        let _ = std::fs::rename(&old, dir.join("murmur"));
    }
    Some(dir.join("murmur").join("settings.json"))
}

/// Missing, unreadable or damaged files give the defaults, so the app always starts.
pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Writes a temp file and renames it over the old one, so a crash never leaves half a file.
pub fn save(path: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A settings path in the temp directory, cleared before the test uses it.
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nps-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn first_launch_defaults_match_the_spec() {
        let s = Settings::default();
        assert_eq!(s.lines, [Line::Title, Line::Artist, Line::Album]);
        assert_eq!(s.listen, Listen::Second);
        assert!(s.by_prefix && s.on_prefix && s.progress_bar && s.song_link && s.play_button);
        assert_eq!(s.paused, Paused::Keep);
        assert_eq!(s.store, "auto");
        assert_eq!(s.placeholder, Placeholder::AppIcon);
    }

    #[test]
    fn save_then_load_gives_the_same_settings() {
        let path = temp("roundtrip");
        let s = Settings {
            paused: Paused::Keep,
            listen: Listen::App,
            button_text: "Listen".into(),
            button_url: "https://example.com".into(),
            ..Settings::default()
        };
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
    }

    #[test]
    fn custom_statuses_survive_a_restart() {
        let path = temp("manual");
        let mut s = Settings::default();
        s.manual.presets.push(crate::manual::ManualPreset { name: "Reading".into(), app_id: "1582017061297848428".into(), lines: ["Chapter 3".into(), String::new()], ..Default::default() });
        s.manual.show("Reading", 1_000);
        save(&path, &s).unwrap();
        let again = load(&path);
        assert_eq!(again.manual, s.manual);
        assert_eq!(again.manual.active.as_deref(), Some("Reading"));
    }

    #[test]
    fn damaged_or_missing_file_gives_the_defaults() {
        let path = temp("damaged");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(load(&path), Settings::default());
        assert_eq!(load(&temp("missing")), Settings::default());
    }

    #[test]
    fn file_missing_new_fields_still_loads() {
        let path = temp("old");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"progress_bar": false}"#).unwrap();
        let s = load(&path);
        assert!(!s.progress_bar);
        assert_eq!(s.store, "auto");
    }

    #[test]
    fn a_site_can_be_switched_off_and_on() {
        let mut s = Settings::default();
        apply(&mut s, Edit::Site("netflix", false));
        apply(&mut s, Edit::Site("netflix", false));
        assert_eq!(s.disabled_sites, ["netflix"], "switching off twice keeps one entry");
        apply(&mut s, Edit::Site("netflix", true));
        assert!(s.disabled_sites.is_empty());
    }

    #[test]
    fn button_needs_text_and_https() {
        assert!(button_ok("Listen", "https://example.com"));
        assert!(!button_ok("", "https://example.com"));
        assert!(!button_ok(&"x".repeat(33), "https://example.com"));
        assert!(!button_ok("Listen", "http://example.com"));
    }

    #[test]
    fn source_search_ignores_case_and_spaces() {
        assert!(matches_search("Prime Video", " prime "));
        assert!(matches_search("Netflix", ""));
        assert!(!matches_search("Netflix", "hulu"));
    }

    #[test]
    fn line_choices_and_labels() {
        assert_eq!(line_choices(0).len(), 6);
        assert!(!line_choices(0).contains(&Line::Nothing));
        assert!(line_choices(1).contains(&Line::Nothing));
        assert_eq!(line_label(Line::TitleArtist), "Title and artist or channel");
        assert_eq!(line_label(Line::Service), "App or site name");
    }

    #[test]
    fn listen_options_show_what_they_would_display() {
        let lines: [String; 3] = ["Getting Older".into(), "Billie Eilish".into(), String::new()];
        assert_eq!(listen_label(Listen::First, &lines, "Apple Music"), "First line (Getting Older)");
        assert_eq!(listen_label(Listen::Second, &lines, "Apple Music"), "Second line (Billie Eilish)");
        assert_eq!(listen_label(Listen::App, &lines, "Apple Music"), "App name (Apple Music)");
        let no_second: [String; 3] = ["Getting Older".into(), String::new(), String::new()];
        assert_eq!(listen_label(Listen::Second, &no_second, "Apple Music"), "Second line (Apple Music)");
    }

    #[test]
    fn by_is_disabled_when_the_only_artist_line_follows_listening_to() {
        let s = Settings { listen: Listen::Second, ..Settings::default() };
        let p = prefixes(&s, "Billie Eilish", "Happier Than Ever", "Listening to");
        assert!(!p.by);
        assert!(p.on);
        assert!(p.note.unwrap().contains("Listening to by Billie Eilish"));
    }

    #[test]
    fn prefixes_are_available_when_they_read_correctly() {
        let s = Settings { listen: Listen::First, ..Settings::default() };
        let p = prefixes(&s, "Billie Eilish", "Happier Than Ever", "Listening to");
        assert!(p.by && p.on && p.note.is_none());
    }
}
