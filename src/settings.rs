//! Settings model, validation and JSON storage.

use crate::manual::Manual;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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

/// The settings that shape a track's status. The global ones live in `Settings`; a source can keep its own copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub lines: [Line; 3],
    pub listen: Listen,
    pub by_prefix: bool,
    pub on_prefix: bool,
    pub progress_bar: bool,
    pub paused: Paused,
    pub song_link: bool,
    pub play_button: bool,
    pub button_text: String,
    pub button_url: String,
    pub placeholder: Placeholder,
    pub detail: Detail,
}

impl Default for Look {
    fn default() -> Self {
        Settings::default().look()
    }
}

/// What one music or video source keeps for itself. Switching `own` off keeps the look for the next time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub own: bool, // uses `look` instead of the global one
    pub look: Look,
}

/// Dota 2's settings: the folder it is set up in, and its status, whose choices fit a match rather than a track.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DotaSource {
    pub own: bool,
    pub dir: String, // the "dota 2 beta" folder the user chose; empty until then
    pub look: DotaLook,
}

/// Everything kept per source, by its key. A source that is not listed follows the global look.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sources {
    pub dota2: DotaSource,
    #[serde(flatten)]
    pub tracks: BTreeMap<String, Source>,
}

/// Source keys: the Apple Music desktop app and Dota 2; sites use their `browser::SITES` key.
pub const DESKTOP: &str = "apple-music";
pub const DOTA: &str = "dota2";

/// What a line of the Dota 2 status can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DotaLine {
    Hero,
    HeroScore,
    LevelScore,
    Level,
    Score,
    TeamScore,
    LastHits,
    Gpm,
    LastHitsGpm,
    Team,
    Game,
    Nothing,
}

/// The Dota 2 status, in a match's own terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DotaLook {
    pub detail: Detail,
    pub lines: [DotaLine; 2],
    pub listen: Listen,
    pub clock: bool,
    pub picture: bool,
    pub dead: bool, // says so while the hero is dead
    pub menu: bool, // shows in the main menu too, while nothing else does
    pub button_text: String,
    pub button_url: String,
}

impl Default for DotaLook {
    fn default() -> Self {
        DotaLook {
            detail: Detail::Full,
            lines: [DotaLine::Hero, DotaLine::LevelScore],
            listen: Listen::First,
            clock: true,
            picture: true,
            dead: true,
            menu: true,
            button_text: String::new(),
            button_url: String::new(),
        }
    }
}

impl DotaLook {
    /// The global look for a match: the hero stands in for the title, level and score for the artist,
    /// and the team for the album. Settings only a track has, such as the progress bar, do not apply.
    fn following(s: &Settings) -> DotaLook {
        let line = |l: Line| match l {
            Line::Title => DotaLine::Hero,
            Line::Artist | Line::ArtistAlbum => DotaLine::LevelScore,
            Line::Album => DotaLine::Team,
            Line::TitleArtist => DotaLine::HeroScore,
            Line::Service => DotaLine::Game,
            Line::Nothing => DotaLine::Nothing,
        };
        DotaLook {
            detail: s.detail,
            lines: [line(s.lines[0]), line(s.lines[1])],
            listen: s.listen,
            clock: true,
            picture: true,
            dead: true,
            menu: true,
            button_text: s.button_text.clone(),
            button_url: s.button_url.clone(),
        }
    }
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
    pub ignore_dota: bool, // Dota 2 matches are not shown
    pub button_text: String,
    pub button_url: String,
    pub store: String, // "auto" = the computer's region, otherwise a storefront code such as "id"
    pub placeholder: Placeholder,
    pub detail: Detail,
    pub custom_when: CustomWhen,
    pub manual: Manual, // the saved custom statuses
    pub browser_token: String, // shared with the browser extension; made on first launch
    pub sources: Sources, // what each source keeps for itself; the settings above are for all the others
}

impl Settings {
    fn look(&self) -> Look {
        Look {
            lines: self.lines,
            listen: self.listen,
            by_prefix: self.by_prefix,
            on_prefix: self.on_prefix,
            progress_bar: self.progress_bar,
            paused: self.paused,
            song_link: self.song_link,
            play_button: self.play_button,
            button_text: self.button_text.clone(),
            button_url: self.button_url.clone(),
            placeholder: self.placeholder,
            detail: self.detail,
        }
    }

    fn with_look(&self, l: &Look) -> Settings {
        let l = l.clone();
        Settings {
            lines: l.lines,
            listen: l.listen,
            by_prefix: l.by_prefix,
            on_prefix: l.on_prefix,
            progress_bar: l.progress_bar,
            paused: l.paused,
            song_link: l.song_link,
            play_button: l.play_button,
            button_text: l.button_text,
            button_url: l.button_url,
            placeholder: l.placeholder,
            detail: l.detail,
            ..self.clone()
        }
    }

    pub fn has_own_look(&self, source: &str) -> bool {
        if source == DOTA { self.sources.dota2.own } else { self.sources.tracks.get(source).is_some_and(|o| o.own) }
    }

    /// The look a Dota 2 match is shown with: its own when it has one, otherwise the global one in a match's terms.
    pub fn dota_look(&self) -> DotaLook {
        if self.sources.dota2.own { self.sources.dota2.look.clone() } else { DotaLook::following(self) }
    }

    /// The settings a source is shown with: its own look when it has one, otherwise the global one.
    pub fn for_source(&self, source: &str) -> Settings {
        match self.sources.tracks.get(source).filter(|o| o.own) {
            Some(own) => self.with_look(&own.look),
            None => self.clone(),
        }
    }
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
            ignore_dota: false,
            button_text: String::new(),
            button_url: String::new(),
            store: "auto".into(),
            placeholder: Placeholder::AppIcon,
            detail: Detail::Full,
            custom_when: CustomWhen::Instead,
            manual: Manual::default(),
            browser_token: String::new(),
            sources: Sources::default(),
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
    IgnoreDota(bool),
    DotaDir(String),
    Site(&'static str, bool), // a site key and whether it is shown
    ButtonText(String),
    ButtonUrl(String),
    Store(String),
    Placeholder(Placeholder),
    Detail(Detail),
    CustomWhen(CustomWhen),
    OwnLook(&'static str, bool),    // a source key and whether it keeps its own look
    For(&'static str, Box<Edit>),   // a change to that source's own look
    Dota(DotaEdit),
}

/// One change to the Dota 2 status.
#[derive(Debug, Clone, PartialEq)]
pub enum DotaEdit {
    Detail(Detail),
    Line(usize, DotaLine),
    Listen(Listen),
    Clock(bool),
    Picture(bool),
    Dead(bool),
    Menu(bool),
    ButtonText(String),
    ButtonUrl(String),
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
        Edit::IgnoreDota(v) => s.ignore_dota = v,
        Edit::DotaDir(v) => s.sources.dota2.dir = v,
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
        Edit::OwnLook(DOTA, own) => {
            // the first time, it starts from the look the match has now
            if own && s.sources.dota2.look == DotaLook::default() {
                s.sources.dota2.look = DotaLook::following(s);
            }
            s.sources.dota2.own = own;
        }
        Edit::OwnLook(key, own) => {
            // the first time, it starts from the look the source has now
            let look = s.look();
            s.sources.tracks.entry(key.into()).or_insert(Source { own, look }).own = own;
        }
        Edit::For(key, edit) => {
            let Some(own) = s.sources.tracks.get(key) else { return };
            let mut edited = s.with_look(&own.look);
            apply(&mut edited, *edit);
            let look = edited.look();
            s.sources.tracks.insert(key.into(), Source { own: true, look });
        }
        Edit::Dota(edit) => {
            let d = &mut s.sources.dota2.look;
            match edit {
                DotaEdit::Detail(v) => d.detail = v,
                DotaEdit::Line(i, v) => d.lines[i] = v,
                DotaEdit::Listen(v) => d.listen = v,
                DotaEdit::Clock(v) => d.clock = v,
                DotaEdit::Picture(v) => d.picture = v,
                DotaEdit::Dead(v) => d.dead = v,
                DotaEdit::Menu(v) => d.menu = v,
                DotaEdit::ButtonText(v) => d.button_text = v,
                DotaEdit::ButtonUrl(v) => d.button_url = v,
            }
        }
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

/// Moves `own_looks`, `dota_look` and `dota_dir` into `sources`. Dota 2 keeps the status it had.
/// shortcut: only builds from before `sources` wrote these; delete this after a few releases.
fn migrate(v: &mut serde_json::Value) {
    let Some(file) = v.as_object_mut() else { return };
    let (looks, look, dir) = (file.remove("own_looks"), file.remove("dota_look"), file.remove("dota_dir"));
    if file.contains_key("sources") || (looks.is_none() && look.is_none() && dir.is_none()) {
        return;
    }
    let mut sources = serde_json::Map::new();
    for (key, old) in looks.as_ref().and_then(|l| l.as_object()).into_iter().flatten() {
        sources.insert(key.clone(), serde_json::json!({ "own": old["on"], "look": old["look"] }));
    }
    let mut dota = serde_json::json!({ "own": look.is_some(), "dir": dir.unwrap_or_else(|| "".into()) });
    if let Some(look) = look {
        dota["look"] = look;
    }
    sources.insert(DOTA.into(), dota);
    file.insert("sources".into(), sources.into());
}

/// Missing, unreadable or damaged files give the defaults, so the app always starts.
pub fn load(path: &Path) -> Settings {
    let read = || {
        let mut v = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        migrate(&mut v);
        serde_json::from_value(v).ok()
    };
    read().unwrap_or_default()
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
    fn a_source_keeps_its_own_look_apart_from_the_global_one() {
        let mut s = Settings::default();
        apply(&mut s, Edit::Progress(false));
        apply(&mut s, Edit::OwnLook("netflix", true));
        assert!(!s.for_source("netflix").progress_bar, "starts from the global look");
        apply(&mut s, Edit::For("netflix", Box::new(Edit::Line(1, Line::Nothing))));
        apply(&mut s, Edit::Progress(true));
        let own = s.for_source("netflix");
        assert_eq!((own.lines[1], own.progress_bar), (Line::Nothing, false));
        assert_eq!((s.lines[1], s.for_source("youtube").progress_bar), (Line::Artist, true));
        apply(&mut s, Edit::OwnLook("netflix", false));
        assert_eq!(s.for_source("netflix").lines[1], Line::Artist, "off follows the global look");
        apply(&mut s, Edit::OwnLook("netflix", true));
        assert_eq!(s.for_source("netflix").lines[1], Line::Nothing, "the choices were kept");
        let path = temp("looks");
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
    }

    #[test]
    fn dota_follows_the_global_look_until_it_has_its_own() {
        let mut s = Settings { lines: [Line::TitleArtist, Line::Album, Line::Nothing], detail: Detail::ServiceOnly, ..Settings::default() };
        let look = s.dota_look();
        assert_eq!((look.lines, look.detail), ([DotaLine::HeroScore, DotaLine::Team], Detail::ServiceOnly));
        apply(&mut s, Edit::OwnLook(DOTA, true));
        assert_eq!(s.dota_look(), look, "starts from what it showed");
        apply(&mut s, Edit::Dota(DotaEdit::Detail(Detail::Full)));
        assert_eq!((s.dota_look().detail, s.detail), (Detail::Full, Detail::ServiceOnly));
        apply(&mut s, Edit::OwnLook(DOTA, false));
        assert_eq!(s.dota_look().detail, Detail::ServiceOnly);
        apply(&mut s, Edit::OwnLook(DOTA, true));
        assert_eq!(s.dota_look().detail, Detail::Full, "the choices were kept");
    }

    #[test]
    fn older_source_settings_move_into_sources() {
        let path = temp("migrate");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"store": "jp", "dota_dir": "E:/dota 2 beta", "dota_look": {"listen": "App"}, "own_looks": {"netflix": {"on": true, "look": {"progress_bar": false}}, "youtube": {"on": false, "look": {"on_prefix": false}}}}"#).unwrap();
        let s = load(&path);
        assert_eq!(s.store, "jp");
        assert_eq!((s.sources.dota2.dir.as_str(), s.sources.dota2.own, s.dota_look().listen), ("E:/dota 2 beta", true, Listen::App));
        assert!(s.has_own_look("netflix") && !s.for_source("netflix").progress_bar);
        assert!(!s.has_own_look("youtube") && !s.sources.tracks["youtube"].look.on_prefix);
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(["own_looks", "dota_look", "dota_dir"].iter().all(|k| v.get(k).is_none()));
        assert!(v["sources"]["dota2"]["dir"].is_string() && v["sources"]["netflix"]["own"] == true);
    }

    /// Reads this computer's real settings file and changes nothing.
    #[test]
    #[ignore = "reads the real settings file"]
    fn live_settings_file_loads() {
        let s = load(&default_path().unwrap());
        assert!(!s.browser_token.is_empty(), "fell back to the defaults");
        println!("dir {:?} own {} look {:?} tracks {:?}", s.sources.dota2.dir, s.sources.dota2.own, s.dota_look(), s.sources.tracks.iter().map(|(k, v)| (k, v.own)).collect::<Vec<_>>());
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
