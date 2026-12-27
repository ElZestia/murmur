//! Settings model, edits and validation. `file.rs` stores them, `prefs.rs` is the part of the app that changes them.

mod file;
pub mod prefs;

pub use file::{default_path, load, save};

use crate::presence::manual::Manual;
use crate::sources::desktop::apple_music;
use crate::sources::games::dota::{self, DotaEdit, DotaOptions, DotaSource};
use crate::sources::games::star_citizen::{self, ScEdit, ScSource};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
pub struct StatusOptions {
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

impl Default for StatusOptions {
    fn default() -> Self {
        Settings::default().options()
    }
}

/// What one music or video source keeps for itself. Switching `override_global` off keeps the options for the next time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    #[serde(alias = "own")] // shortcut: as below
    pub override_global: bool, // uses `options` instead of the global ones
    #[serde(alias = "look")] // shortcut: the name before the first release with sources; delete this after a few releases
    pub options: StatusOptions,
}

/// Everything kept per source, by its key. A source that is not listed follows the global options.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sources {
    pub dota2: DotaSource,
    #[serde(flatten)]
    pub tracks: BTreeMap<String, Source>,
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
    pub disabled_sites: Vec<String>, // keys of the other sources that are not shown; the name is from when only sites were in it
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
    pub star_citizen: ScSource, // not in `sources`: 0.1.x reads any unknown entry there as a music source, fails, and drops every setting
}

impl Settings {
    fn options(&self) -> StatusOptions {
        StatusOptions {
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

    fn with_options(&self, l: &StatusOptions) -> Settings {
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

    /// Whether a source may reach Discord. Apple Music and the games have a switch of their own in the file; any other is on until it is listed.
    pub fn shows(&self, source: &str) -> bool {
        match source {
            apple_music::KEY => !self.ignore_desktop,
            dota::KEY => !self.ignore_dota,
            star_citizen::KEY => self.star_citizen.on,
            _ => !self.disabled_sites.iter().any(|k| k == source),
        }
    }

    pub fn overrides_global(&self, source: &str) -> bool {
        if source == dota::KEY { self.sources.dota2.override_global } else { self.sources.tracks.get(source).is_some_and(|o| o.override_global) }
    }

    /// The options a Dota 2 match is shown with: its own when it keeps them, otherwise the global ones in a match's terms.
    pub fn dota_options(&self) -> DotaOptions {
        if self.sources.dota2.override_global { self.sources.dota2.options.clone() } else { DotaOptions::following(self) }
    }

    /// The settings a source is shown with: its own options when it keeps them, otherwise the global ones.
    pub fn for_source(&self, source: &str) -> Settings {
        match self.sources.tracks.get(source).filter(|o| o.override_global) {
            Some(source) => self.with_options(&source.options),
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
            star_citizen: ScSource::default(),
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
    Show(&'static str, bool), // a source key and whether it is shown
    DotaDir(String),
    ButtonText(String),
    ButtonUrl(String),
    Store(String),
    Placeholder(Placeholder),
    Detail(Detail),
    CustomWhen(CustomWhen),
    OverrideGlobal(&'static str, bool), // a source key and whether its options replace the global ones
    For(&'static str, Box<Edit>),       // a change to that source's options
    Dota(DotaEdit),
    StarCitizen(ScEdit),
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
        Edit::Show(apple_music::KEY, shown) => s.ignore_desktop = !shown,
        Edit::Show(dota::KEY, shown) => s.ignore_dota = !shown,
        Edit::Show(star_citizen::KEY, shown) => s.star_citizen.on = shown,
        Edit::DotaDir(v) => s.sources.dota2.dir = v,
        Edit::Show(key, shown) => {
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
        Edit::OverrideGlobal(dota::KEY, on) => {
            // the first time, it starts from the options the match has now
            if on && s.sources.dota2.options == DotaOptions::default() {
                s.sources.dota2.options = DotaOptions::following(s);
            }
            s.sources.dota2.override_global = on;
        }
        Edit::OverrideGlobal(key, override_global) => {
            // the first time, it starts from the options the source has now
            let options = s.options();
            s.sources.tracks.entry(key.into()).or_insert(Source { override_global, options }).override_global = override_global;
        }
        Edit::For(key, edit) => {
            let Some(source) = s.sources.tracks.get(key) else { return };
            let mut edited = s.with_options(&source.options);
            apply(&mut edited, *edit);
            let options = edited.options();
            s.sources.tracks.insert(key.into(), Source { override_global: true, options });
        }
        Edit::Dota(edit) => s.sources.dota2.options.apply(edit),
        Edit::StarCitizen(edit) => s.star_citizen.apply(edit),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::games::dota::DotaLine;
    use std::path::PathBuf;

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
    fn portable_settings_sit_beside_the_exe_whatever_its_name() {
        let dir = PathBuf::from("usb");
        for exe in ["murmur_0.1.0_x64-portable.exe", "renamed.exe"] {
            assert_eq!(file::portable_path(&dir.join(exe)), dir.join("murmur-settings.json"));
        }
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
        s.manual.presets.push(crate::presence::manual::ManualPreset { name: "Reading".into(), app_id: "1582017061297848428".into(), lines: ["Chapter 3".into(), String::new()], ..Default::default() });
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
    fn a_source_can_be_switched_off_and_on() {
        let mut s = Settings::default();
        assert!(!s.shows(star_citizen::KEY), "the player has to choose to share this one");
        apply(&mut s, Edit::Show(star_citizen::KEY, true));
        for (key, _) in crate::sources::all() {
            assert!(s.shows(key), "{key} is on");
            apply(&mut s, Edit::Show(key, false));
            assert!(!s.shows(key), "{key}");
        }
        assert!(s.ignore_desktop && s.ignore_dota, "these two keep their own switch in the file");
        apply(&mut s, Edit::Show("netflix", false));
        assert_eq!(s.disabled_sites.iter().filter(|k| *k == "netflix").count(), 1, "switching off twice keeps one entry");
        for (key, _) in crate::sources::all() {
            apply(&mut s, Edit::Show(key, true));
        }
        apply(&mut s, Edit::Show(star_citizen::KEY, false));
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn a_source_keeps_its_own_options_apart_from_the_global_one() {
        let mut s = Settings::default();
        apply(&mut s, Edit::Progress(false));
        apply(&mut s, Edit::OverrideGlobal("netflix", true));
        assert!(!s.for_source("netflix").progress_bar, "starts from the global options");
        apply(&mut s, Edit::For("netflix", Box::new(Edit::Line(1, Line::Nothing))));
        apply(&mut s, Edit::Progress(true));
        let shown = s.for_source("netflix");
        assert_eq!((shown.lines[1], shown.progress_bar), (Line::Nothing, false));
        assert_eq!((s.lines[1], s.for_source("youtube").progress_bar), (Line::Artist, true));
        apply(&mut s, Edit::OverrideGlobal("netflix", false));
        assert_eq!(s.for_source("netflix").lines[1], Line::Artist, "off follows the global options");
        apply(&mut s, Edit::OverrideGlobal("netflix", true));
        assert_eq!(s.for_source("netflix").lines[1], Line::Nothing, "the choices were kept");
        let path = temp("options");
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
    }

    #[test]
    fn dota_follows_the_global_options_until_it_has_its_own() {
        let mut s = Settings { lines: [Line::TitleArtist, Line::Album, Line::Nothing], detail: Detail::ServiceOnly, ..Settings::default() };
        let options = s.dota_options();
        assert_eq!((options.lines, options.detail), ([DotaLine::HeroScore, DotaLine::Team], Detail::ServiceOnly));
        apply(&mut s, Edit::OverrideGlobal(dota::KEY, true));
        assert_eq!(s.dota_options(), options, "starts from what it showed");
        apply(&mut s, Edit::Dota(DotaEdit::Detail(Detail::Full)));
        assert_eq!((s.dota_options().detail, s.detail), (Detail::Full, Detail::ServiceOnly));
        apply(&mut s, Edit::OverrideGlobal(dota::KEY, false));
        assert_eq!(s.dota_options().detail, Detail::ServiceOnly);
        apply(&mut s, Edit::OverrideGlobal(dota::KEY, true));
        assert_eq!(s.dota_options().detail, Detail::Full, "the choices were kept");
    }

    #[test]
    fn older_source_settings_move_into_sources() {
        let path = temp("migrate");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"store": "jp", "dota_dir": "E:/dota 2 beta", "dota_look": {"listen": "App"}, "own_looks": {"netflix": {"on": true, "look": {"progress_bar": false}}, "youtube": {"on": false, "look": {"on_prefix": false}}}}"#).unwrap();
        let s = load(&path);
        assert_eq!(s.store, "jp");
        assert_eq!((s.sources.dota2.dir.as_str(), s.sources.dota2.override_global, s.dota_options().listen), ("E:/dota 2 beta", true, Listen::App));
        assert!(s.overrides_global("netflix") && !s.for_source("netflix").progress_bar);
        assert!(!s.overrides_global("youtube") && !s.sources.tracks["youtube"].options.on_prefix);
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(["own_looks", "dota_look", "dota_dir"].iter().all(|k| v.get(k).is_none()));
        assert!(v["sources"]["dota2"]["dir"].is_string() && v["sources"]["netflix"]["override_global"] == true);
    }

    #[test]
    fn options_saved_under_their_old_name_still_load() {
        let path = temp("alias");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"sources": {"dota2": {"own": true, "look": {"clock": false}}, "netflix": {"own": true, "look": {"progress_bar": false}}}}"#).unwrap();
        let s = load(&path);
        assert!(!s.dota_options().clock && !s.for_source("netflix").progress_bar);
        save(&path, &s).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("\"own\"") && !text.contains("\"look\""));
        assert_eq!(load(&path), s);
    }

    #[test]
    fn a_game_added_later_does_not_break_the_file_for_older_versions() {
        let path = temp("newer");
        let mut s = Settings::default();
        apply(&mut s, Edit::Show(star_citizen::KEY, true));
        apply(&mut s, Edit::StarCitizen(ScEdit::Passphrase("a-b-c".into())));
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["sources"].as_object().unwrap().keys().collect::<Vec<_>>(), ["dota2"], "0.1.x can only read music sources besides this");
    }

    /// Reads this computer's real settings file and changes nothing.
    #[test]
    #[ignore = "reads the real settings file"]
    fn live_settings_file_loads() {
        let s = load(&default_path().unwrap());
        assert!(!s.browser_token.is_empty(), "fell back to the defaults");
        println!("dir {:?} override {} options {:?} tracks {:?}", s.sources.dota2.dir, s.sources.dota2.override_global, s.dota_options(), s.sources.tracks.iter().map(|(k, v)| (k, v.override_global)).collect::<Vec<_>>());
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
