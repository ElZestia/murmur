//! Pure builder for the Discord card, shared by Discord and the Settings preview.

use crate::cover::Lookup;
use crate::manual::{Clock, Kind, ManualPreset};
use crate::settings::{CustomWhen, Detail, Line, Listen, Paused, Placeholder, Settings};
use crate::source::Track;
use std::time::Duration;

/// The Discord app the status is shown under.
#[derive(Debug, Clone, PartialEq)]
pub struct AppInfo {
    pub id: String,
    pub name: String,
    pub icon: Option<String>, // icon hash from Discord's /rpc answer
}

/// Which field the text after "Listening to" comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    First,
    Second,
    App,
}

/// The status as the user shapes it: everything Discord receives, before Discord's text limits.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub lines: [String; 3], // empty string = not shown
    pub under: Under,
    pub under_text: String,
    pub link: Option<(usize, String)>, // (index of the song-name line, Apple Music URL)
    pub buttons: Vec<(String, String)>, // (label, URL), in display order
    pub large_image: Option<String>,
    pub paused: bool,
    pub position: f64, // seconds
    pub duration: f64, // seconds
    pub progress_bar: bool,
    pub source: Service, // where it plays: the small image, and "Watching" for a video
    pub own: Option<Own>, // set for a saved status
}

/// Where a track plays: its name, whether it is a video, and the icon the small image shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Service {
    pub name: String,
    pub video: bool,
    pub icon: String,
}

/// The service for a page's host (Apple Music for the desktop app passes its own host); any other host is a YouTube video.
pub fn service(host: &str) -> Service {
    let (name, video, domain) = match host {
        "music.apple.com" => ("Apple Music", false, "music.apple.com"),
        "music.youtube.com" => ("YouTube Music", false, "music.youtube.com"),
        "www.netflix.com" => ("Netflix", true, "netflix.com"),
        "www.primevideo.com" => ("Prime Video", true, "primevideo.com"),
        s if s.ends_with("crunchyroll.com") => ("Crunchyroll", true, "crunchyroll.com"), // the player is an iframe on static.crunchyroll.com
        _ => ("YouTube", true, "youtube.com"),
    };
    Service { name: name.into(), video, icon: format!("https://www.google.com/s2/favicons?domain={domain}&sz=128") }
}

/// Returns what to show for the track, or `None` when the status should be cleared.
/// Port of the prototype's `presence()` and `lineTexts()`.
pub fn build(track: &Track, s: &Settings, lookup: &Lookup, app: &AppInfo, source: &Service) -> Option<Card> {
    if track.paused && s.paused == Paused::Clear {
        return None;
    }
    if s.detail == Detail::ServiceOnly {
        // privacy: nothing about the song, only where it plays
        let large_image = match (&app.icon, s.placeholder) {
            (Some(icon), Placeholder::AppIcon) => Some(format!("https://cdn.discordapp.com/app-icons/{}/{icon}.png", app.id)),
            _ => None,
        };
        return Some(Card {
            lines: [source.name.clone(), String::new(), String::new()],
            under: Under::App,
            under_text: app.name.clone(),
            link: None,
            buttons: Vec::new(),
            large_image,
            paused: track.paused,
            position: 0.0,
            duration: 0.0,
            progress_bar: false,
            source: source.clone(),
            own: None,
        });
    }
    let listen_idx = match s.listen {
        Listen::First => Some(0),
        Listen::Second => Some(1),
        Listen::App => None,
    };
    let lines: [String; 3] = std::array::from_fn(|i| line_text(s, track, i, listen_idx, &source.name));
    let (under, under_text) = match s.listen {
        Listen::First if !lines[0].is_empty() => (Under::First, lines[0].clone()),
        Listen::Second if !lines[1].is_empty() => (Under::Second, lines[1].clone()),
        _ => (Under::App, app.name.clone()),
    };
    // only the first two lines can be links in Discord; link whichever holds the song name
    let link = if s.song_link {
        lookup.link.as_ref().and_then(|url| {
            (0..2)
                .find(|&i| !lines[i].is_empty() && matches!(s.lines[i], Line::Title | Line::TitleArtist))
                .map(|i| (i, url.clone()))
        })
    } else {
        None
    };
    let mut buttons = Vec::new();
    if s.play_button
        && let Some(url) = &lookup.link {
            buttons.push((play_label(url).to_string(), url.clone()));
        }
    if crate::settings::button_ok(&s.button_text, &s.button_url) {
        buttons.push((s.button_text.clone(), s.button_url.clone()));
    }
    let large_image = match (&lookup.cover, s.placeholder, &app.icon) {
        (Some(cover), _, _) => Some(cover.clone()),
        (None, Placeholder::AppIcon, Some(icon)) => Some(format!("https://cdn.discordapp.com/app-icons/{}/{icon}.png", app.id)),
        _ => None,
    };
    Some(Card {
        lines,
        under,
        under_text,
        link,
        buttons,
        large_image,
        paused: track.paused,
        position: track.position,
        duration: track.duration,
        progress_bar: s.progress_bar,
        source: source.clone(),
        own: None,
    })
}

/// The button names the service its link opens: a YouTube link gets a YouTube button.
fn play_label(url: &str) -> &'static str {
    if url.starts_with("https://music.youtube.com/") {
        "Play on YouTube Music"
    } else if url.starts_with("https://www.youtube.com/") || url.starts_with("https://youtube.com/") {
        "Play on YouTube"
    } else if url.starts_with("https://www.netflix.com/") {
        "Watch on Netflix"
    } else if url.starts_with("https://www.primevideo.com/") {
        "Watch on Prime Video"
    } else if url.starts_with("https://www.crunchyroll.com/") {
        "Watch on Crunchyroll"
    } else {
        "Play on Apple Music"
    }
}

// A prefix never goes on the first line, nor on the line Discord repeats after "Listening to"
// (it would read "Listening to by Billie Eilish").
fn line_text(s: &Settings, t: &Track, i: usize, listen_idx: Option<usize>, service: &str) -> String {
    let prefix_ok = i > 0 && Some(i) != listen_idx;
    let by = if prefix_ok && s.by_prefix { "by " } else { "" };
    let on = if prefix_ok && s.on_prefix { "on " } else { "" };
    match s.lines[i] {
        Line::Title => t.title.clone(),
        Line::Artist => format!("{by}{}", t.artist),
        Line::Album => format!("{on}{}", t.album),
        Line::TitleArtist => format!("{} - {}", t.title, t.artist),
        Line::ArtistAlbum => format!("{} - {}", t.artist, t.album),
        Line::Service => service.to_string(),
        Line::Nothing => String::new(),
    }
}

/// What a saved status adds to the card: its own application, type and extras.
#[derive(Debug, Clone, PartialEq)]
pub struct Own {
    pub app_id: String,
    pub title: Option<String>, // replaces the application's name on the card
    pub kind: Kind,
    pub large_text: String,
    pub small_image: Option<String>,
    pub small_text: String,
    pub clock: Clock, // the time Discord shows for it
}

impl Card {
    /// The type of activity this status is shown as.
    pub fn kind(&self) -> Kind {
        match &self.own {
            Some(own) => own.kind,
            None if self.source.video => Kind::Watching,
            None => Kind::Listening,
        }
    }
}

/// The saved status on show now, with its track (so the sender sees a change) and its card.
/// `WhenIdle` keeps it back while something plays.
pub fn manual_show(s: &Settings, playing: bool, now: i64, app: &AppInfo) -> Option<(Track, Card)> {
    if playing && s.custom_when == CustomWhen::WhenIdle {
        return None;
    }
    let (preset, since) = s.manual.current()?;
    let elapsed = (now - since).max(0) as f64 / 1000.0;
    let track = Track { title: format!("status:{}", preset.name), artist: String::new(), album: String::new(), duration: 0.0, position: elapsed, paused: false };
    Some((track, manual_card(preset, app, elapsed, preset.clock(since, now))))
}

/// The card for a saved status. Its title is the status name, since the application's own name is not known here.
pub fn manual_card(p: &ManualPreset, app: &AppInfo, elapsed: f64, clock: Clock) -> Card {
    let buttons = p.buttons.iter().filter(|b| !b.label.is_empty()).map(|b| (b.label.clone(), b.url.clone())).collect();
    Card {
        lines: [p.lines[0].clone(), p.lines[1].clone(), String::new()],
        under: Under::App,
        under_text: p.name.clone(),
        link: None,
        buttons,
        large_image: (!p.large_image.is_empty()).then(|| p.large_image.clone()),
        paused: false,
        position: elapsed,
        duration: 0.0,
        progress_bar: false,
        source: Service { name: app.name.clone(), video: false, icon: String::new() },
        own: Some(Own {
            app_id: p.app_id.clone(),
            title: None,
            kind: p.kind,
            large_text: p.large_text.clone(),
            small_image: (!p.small_image.is_empty()).then(|| p.small_image.clone()),
            small_text: p.small_text.clone(),
            clock,
        }),
    }
}

/// What Discord's public application endpoint said about an ID.
#[derive(Debug, Clone, PartialEq)]
pub enum AppCheck {
    Found(AppInfo),
    Unknown,
    Unchecked,
}

/// 200 gives the name and icon, 404 means no such app, anything else (or a bad body) is unchecked.
pub fn parse_app(id: &str, status: u16, body: &str) -> AppCheck {
    match status {
        404 => AppCheck::Unknown,
        200 => match serde_json::from_str::<serde_json::Value>(body).ok().and_then(|v| {
            let name = v["name"].as_str()?.to_string();
            Some(AppInfo { id: id.into(), name, icon: v["icon"].as_str().map(String::from) })
        }) {
            Some(info) => AppCheck::Found(info),
            None => AppCheck::Unchecked,
        },
        _ => AppCheck::Unchecked,
    }
}

/// Asks Discord for the app's name. Network trouble is unchecked, never an error.
pub async fn check_app(client: &reqwest::Client, id: &str) -> AppCheck {
    let url = format!("https://discord.com/api/v10/applications/{id}/rpc");
    let Ok(res) = client.get(url).timeout(Duration::from_secs(3)).send().await else {
        return AppCheck::Unchecked;
    };
    let status = res.status().as_u16();
    let body = res.text().await.unwrap_or_default();
    parse_app(id, status, &body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::{Kind, ManualPreset};
    use crate::settings::{CustomWhen, Line, Listen, Paused, Placeholder};

    const SONG_URL: &str = "https://music.apple.com/id/album/getting-older/1";
    const COVER: &str = "https://is1.example/512x512bb.jpg";

    fn song() -> Track {
        Track {
            title: "Getting Older".into(),
            artist: "Billie Eilish".into(),
            album: "Happier Than Ever".into(),
            duration: 244.0,
            position: 134.0,
            paused: false,
        }
    }

    fn app() -> AppInfo {
        AppInfo { id: "1582017061297848428".into(), name: "Apple Music".into(), icon: Some("abc123".into()) }
    }

    fn apple() -> Service {
        service("music.apple.com")
    }

    fn full_lookup() -> Lookup {
        Lookup { cover: Some(COVER.into()), link: Some(SONG_URL.into()) }
    }

    fn card_with(settings: Settings) -> Option<Card> {
        build(&song(), &settings, &full_lookup(), &app(), &apple())
    }

    fn with_lines(lines: [Line; 3]) -> Settings {
        Settings { lines, ..Settings::default() }
    }

    #[test]
    fn default_lines_show_title_artist_album() {
        let c = card_with(Settings::default()).unwrap();
        assert_eq!(c.lines, ["Getting Older", "Billie Eilish", "on Happier Than Ever"]);
        assert_eq!((c.under, c.under_text.as_str()), (Under::Second, "Billie Eilish"));
    }

    #[test]
    fn combined_line_joins_with_dash_and_hides_empty_second_line() {
        let c = card_with(with_lines([Line::TitleArtist, Line::Nothing, Line::Nothing])).unwrap();
        assert_eq!(c.lines[0], "Getting Older - Billie Eilish");
        assert_eq!(c.lines[1], "");
    }

    #[test]
    fn nothing_lines_are_left_out() {
        let c = card_with(with_lines([Line::Title, Line::Nothing, Line::Nothing])).unwrap();
        assert_eq!(c.lines, ["Getting Older", "", ""]);
    }

    #[test]
    fn after_listening_to_follows_its_choice() {
        let first = card_with(Settings { listen: Listen::First, ..Settings::default() }).unwrap();
        assert_eq!((first.under, first.under_text.as_str()), (Under::First, "Getting Older"));
        let second = card_with(Settings { listen: Listen::Second, ..Settings::default() }).unwrap();
        assert_eq!((second.under, second.under_text.as_str()), (Under::Second, "Billie Eilish"));
        let app_name = card_with(Settings { listen: Listen::App, ..Settings::default() }).unwrap();
        assert_eq!((app_name.under, app_name.under_text.as_str()), (Under::App, "Apple Music"));
    }

    #[test]
    fn album_after_listening_to_second_line() {
        let c = card_with(with_lines([Line::Title, Line::Album, Line::Nothing])).unwrap();
        assert_eq!(c.under_text, "Happier Than Ever");
    }

    #[test]
    fn empty_second_line_falls_back_to_app_name() {
        let c = card_with(with_lines([Line::Title, Line::Nothing, Line::Album])).unwrap();
        assert_eq!((c.under, c.under_text.as_str()), (Under::App, "Apple Music"));
    }

    #[test]
    fn by_and_on_only_where_they_read_correctly() {
        let by_on = |listen| Settings { listen, ..Settings::default() };
        let first = card_with(by_on(Listen::First)).unwrap();
        assert_eq!(first.lines[1..], ["by Billie Eilish".to_string(), "on Happier Than Ever".to_string()]);
        let second = card_with(by_on(Listen::Second)).unwrap();
        assert_eq!(second.lines[1..], ["Billie Eilish".to_string(), "on Happier Than Ever".to_string()]);
        let off = card_with(Settings { by_prefix: false, on_prefix: false, listen: Listen::First, ..Settings::default() }).unwrap();
        assert_eq!(off.lines[1..], ["Billie Eilish".to_string(), "Happier Than Ever".to_string()]);
    }

    #[test]
    fn link_goes_on_first_or_second_line_holding_the_song_name() {
        let link = |lines| card_with(with_lines(lines)).unwrap().link;
        assert_eq!(link([Line::Title, Line::Artist, Line::Album]), Some((0, SONG_URL.into())));
        assert_eq!(link([Line::Artist, Line::Title, Line::Album]), Some((1, SONG_URL.into())));
        assert_eq!(link([Line::TitleArtist, Line::Nothing, Line::Nothing]), Some((0, SONG_URL.into())));
        assert_eq!(link([Line::Artist, Line::Album, Line::Title]), None, "a third line is never a link");
        assert_eq!(card_with(Settings { song_link: false, ..Settings::default() }).unwrap().link, None);
        let no_link = Lookup { cover: Some(COVER.into()), link: None };
        assert_eq!(build(&song(), &Settings::default(), &no_link, &app(), &apple()).unwrap().link, None);
    }

    #[test]
    fn buttons_are_play_then_custom_and_must_be_valid() {
        let play = ("Play on Apple Music".to_string(), SONG_URL.to_string());
        let custom = |text: &str, url: &str| Settings { button_text: text.into(), button_url: url.into(), ..Settings::default() };
        assert_eq!(card_with(Settings::default()).unwrap().buttons, vec![play.clone()]);
        let both = card_with(custom("Listen", "https://example.com")).unwrap().buttons;
        assert_eq!(both, vec![play.clone(), ("Listen".into(), "https://example.com".into())]);
        assert_eq!(card_with(custom("Listen", "http://example.com")).unwrap().buttons, vec![play.clone()]);
        assert_eq!(card_with(custom("", "https://example.com")).unwrap().buttons, vec![play.clone()]);
        assert_eq!(card_with(custom(&"x".repeat(33), "https://example.com")).unwrap().buttons, vec![play.clone()]);
        let no_play = Settings { play_button: false, ..custom("Listen", "https://example.com") };
        assert_eq!(card_with(no_play).unwrap().buttons, vec![("Listen".into(), "https://example.com".into())]);
    }

    #[test]
    fn no_apple_music_link_drops_only_the_play_button() {
        let no_link = Lookup { cover: Some(COVER.into()), link: None };
        let s = Settings { button_text: "Listen".into(), button_url: "https://example.com".into(), ..Settings::default() };
        let c = build(&song(), &s, &no_link, &app(), &apple()).unwrap();
        assert_eq!(c.buttons, vec![("Listen".to_string(), "https://example.com".to_string())]);
    }

    #[test]
    fn placeholder_is_app_icon_or_nothing_when_no_cover() {
        let no_cover = Lookup { cover: None, link: Some(SONG_URL.into()) };
        let icon = build(&song(), &Settings::default(), &no_cover, &app(), &apple()).unwrap();
        assert_eq!(icon.large_image.as_deref(), Some("https://cdn.discordapp.com/app-icons/1582017061297848428/abc123.png"));
        let none = Settings { placeholder: Placeholder::NoPicture, ..Settings::default() };
        assert_eq!(build(&song(), &none, &no_cover, &app(), &apple()).unwrap().large_image, None);
        assert_eq!(card_with(Settings::default()).unwrap().large_image.as_deref(), Some(COVER));
    }

    #[test]
    fn app_check_reads_name_and_icon_or_marks_unknown() {
        let body = r#"{"id":"1582017061297848428","name":"Apple Music","icon":"abc123"}"#;
        assert_eq!(
            parse_app("1582017061297848428", 200, body),
            AppCheck::Found(AppInfo { id: "1582017061297848428".into(), name: "Apple Music".into(), icon: Some("abc123".into()) })
        );
        assert_eq!(parse_app("123456789012345678", 404, ""), AppCheck::Unknown);
        assert_eq!(parse_app("123456789012345678", 500, ""), AppCheck::Unchecked);
        assert_eq!(parse_app("123456789012345678", 200, "not json"), AppCheck::Unchecked);
    }

    #[tokio::test]
    #[ignore = "hits Discord's servers"]
    async fn live_app_check() {
        let got = check_app(&reqwest::Client::new(), "1582017061297848428").await;
        println!("{got:?}");
        assert!(matches!(got, AppCheck::Found(ref a) if a.name == "Apple Music"));
    }

    #[test]
    fn the_play_button_names_the_service_it_opens() {
        assert_eq!(play_label("https://music.youtube.com/watch?v=a"), "Play on YouTube Music");
        assert_eq!(play_label("https://www.youtube.com/watch?v=a"), "Play on YouTube");
        assert_eq!(play_label("https://music.apple.com/us/album/x/1?i=2"), "Play on Apple Music");
        assert_eq!(play_label("https://www.netflix.com/watch/1"), "Watch on Netflix");
        assert_eq!(play_label("https://www.crunchyroll.com/watch/a/b"), "Watch on Crunchyroll");
    }

    #[test]
    fn the_small_image_names_the_service_and_only_video_is_watching() {
        let card = |host: &str| build(&song(), &Settings::default(), &full_lookup(), &app(), &service(host)).unwrap();
        assert!(!card("music.youtube.com").source.video);
        assert!(card("www.youtube.com").source.video);
        for host in ["www.netflix.com", "www.primevideo.com", "static.crunchyroll.com"] {
            assert!(card(host).source.video, "{host}");
        }
        assert_eq!(card("www.netflix.com").source.name, "Netflix");
        assert_eq!(card("static.crunchyroll.com").source.name, "Crunchyroll");
        assert_eq!(card("music.apple.com").source.name, "Apple Music");
        assert_eq!(card("www.youtube.com").source.icon, "https://www.google.com/s2/favicons?domain=youtube.com&sz=128");
    }

    #[test]
    fn service_only_leaks_nothing_about_the_song() {
        let s = Settings { detail: Detail::ServiceOnly, button_text: "Listen".into(), button_url: "https://example.com".into(), ..Settings::default() };
        let c = card_with(s).unwrap();
        assert_eq!(c.lines, ["Apple Music", "", ""]);
        assert!(c.link.is_none() && c.buttons.is_empty() && !c.progress_bar);
        assert!(c.large_image.unwrap().contains("app-icons"), "the app icon, not the cover");
    }

    #[test]
    fn a_saved_status_shows_its_own_card_and_waits_for_idle_when_asked() {
        let preset = ManualPreset { name: "Reading".into(), app_id: "1234567890123456789".into(), lines: ["Chapter 3".into(), String::new()], ..Default::default() };
        let mut s = Settings::default();
        s.manual.presets.push(preset);
        s.manual.show("Reading", 1_000);
        let (track, card) = manual_show(&s, false, 61_000, &app()).unwrap();
        assert_eq!(card.lines[0], "Chapter 3");
        assert_eq!(card.kind(), Kind::Listening);
        assert_eq!(card.own.as_ref().unwrap().app_id, "1234567890123456789");
        assert_eq!(track.position, 60.0, "counts from when it was turned on");
        s.custom_when = CustomWhen::WhenIdle;
        assert!(manual_show(&s, true, 61_000, &app()).is_none());
        s.manual.stop();
        assert!(manual_show(&s, false, 61_000, &app()).is_none());
    }

    #[test]
    fn paused_shows_as_paused_by_default_and_clears_when_asked() {
        let paused = Track { paused: true, position: 134.0, ..song() };
        let clear = Settings { paused: Paused::Clear, ..Settings::default() };
        assert_eq!(build(&paused, &clear, &full_lookup(), &app(), &apple()), None);
        let keep = Settings::default();
        let c = build(&paused, &keep, &full_lookup(), &app(), &apple()).unwrap();
        assert!(c.paused);
        assert_eq!(c.position, 134.0);
    }
}
