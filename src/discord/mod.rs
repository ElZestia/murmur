//! Discord IPC: Card to Activity, text limits, change detection, connection lifecycle.

pub mod link;

use crate::presence::manual::{Clock, Kind};
use crate::presence::{Card, Under};
use crate::settings::Settings;
use crate::sources::Track;
use discord_rich_presence::{activity::*, DiscordIpc, DiscordIpcClient};

/// Start times closer than this count as the same playback position.
const SAME_POSITION_MS: i64 = 3_000;
/// A new track waits this long for its cover lookup before it is sent without one.
const LOOKUP_WAIT_MS: u64 = 3_000;

/// Makes a text field Discord accepts: 2 to 128 characters, longer text cut with "…", one character padded.
/// Empty text returns `None`, so the field is left out.
pub fn fit(text: &str) -> Option<String> {
    match text.chars().count() {
        0 => None,
        1 => Some(format!("{text}\u{200B}")), // shortcut: zero-width space; fall back to U+2800 if Discord strips it
        n if n <= 128 => Some(text.to_string()),
        _ => Some(text.chars().take(127).chain(std::iter::once('…')).collect()),
    }
}

/// What was last sent, used to decide whether a new update is needed.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub key: String, // track identity
    pub settings: Settings,
    pub large_image: Option<String>,
    pub paused: bool,
    pub start_ms: i64,
}

impl Shown {
    pub fn new(track: &Track, settings: &Settings, card: &Card, now_ms: i64) -> Shown {
        Shown {
            key: track.key(),
            settings: settings.clone(),
            large_image: card.large_image.clone(),
            paused: track.paused,
            start_ms: now_ms - (track.position * 1000.0) as i64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Skip,
    Wait,
    Send,
}

/// Decides whether to update Discord now, given what it was last sent and what should show now.
/// `waited_ms` is how long the current track has been waiting for its cover lookup.
pub fn decide(shown: Option<&Shown>, next: Option<&Shown>, lookup_pending: bool, waited_ms: u64) -> Step {
    let Some(next) = next else {
        return if shown.is_some() { Step::Send } else { Step::Skip }; // clearing
    };
    let new_track = shown.is_none_or(|s| s.key != next.key);
    if new_track && lookup_pending && waited_ms < LOOKUP_WAIT_MS {
        return Step::Wait;
    }
    match shown {
        Some(s)
            if !new_track
                && s.settings == next.settings
                && s.paused == next.paused
                && s.large_image == next.large_image
                && (s.start_ms - next.start_ms).abs() < SAME_POSITION_MS =>
        {
            Step::Skip
        }
        _ => Step::Send,
    }
}

/// Card to Discord activity. Text is shortened with `fit`; the timestamps are milliseconds.
pub fn activity(card: &Card, now_ms: i64) -> Activity<'static> {
    let display = match card.under {
        Under::First => StatusDisplayType::Details,
        Under::Second => StatusDisplayType::State,
        Under::App => StatusDisplayType::Name,
    };
    let kind = match card.kind() {
        Kind::Playing => ActivityType::Playing,
        Kind::Listening => ActivityType::Listening,
        Kind::Watching => ActivityType::Watching,
        Kind::Competing => ActivityType::Competing,
    };
    let mut a = Activity::new().activity_type(kind).status_display_type(display);
    if let Some(title) = card.extras.as_ref().and_then(|extras| extras.title.as_deref()).and_then(fit) {
        a = a.name(title);
    }
    if let Some(d) = fit(&card.lines[0]) {
        a = a.details(d);
    }
    if let Some(s) = fit(&card.lines[1]) {
        a = a.state(s);
    }
    if let Some((line, url)) = &card.link {
        a = if *line == 0 { a.details_url(url.clone()) } else { a.state_url(url.clone()) };
    }
    // a saved status brings its own texts and small image; a track shows its service and its third line
    let name = if card.paused { format!("Paused, {}", card.source.name) } else { card.source.name.clone() };
    let (large_text, small_image, small_text) = match &card.extras {
        Some(extras) => (extras.large_text.clone(), extras.small_image.clone(), extras.small_text.clone()),
        None => (card.lines[2].clone(), (!card.source.icon.is_empty()).then(|| card.source.icon.clone()), name),
    };
    let mut assets = Assets::new();
    if let Some(t) = fit(&large_text) {
        assets = assets.large_text(t);
    }
    if let Some(img) = &card.large_image {
        assets = assets.large_image(img.clone());
    }
    if let Some(img) = small_image {
        assets = assets.small_image(img);
    }
    if let Some(t) = fit(&small_text) {
        assets = assets.small_text(t);
    }
    a = a.assets(assets);
    // a saved status shows the clock it was given; a track always counts from where it is
    let timestamps = match &card.extras {
        Some(extras) => match extras.clock {
            Clock::Off => None,
            Clock::From(ms) => Some(Timestamps::new().start(ms)),
            Clock::Until(ms) => Some(Timestamps::new().end(ms)),
        },
        None if !card.paused => {
            let start = now_ms - (card.position * 1000.0) as i64;
            let mut ts = Timestamps::new().start(start);
            if card.progress_bar {
                ts = ts.end(start + (card.duration * 1000.0) as i64);
            }
            Some(ts)
        }
        None => None,
    };
    if let Some(ts) = timestamps {
        a = a.timestamps(ts);
    }
    if !card.buttons.is_empty() {
        a = a.buttons(card.buttons.iter().map(|(label, url)| Button::new(label.clone(), url.clone())).collect());
    }
    a
}

/// The logged-in Discord user, from the READY reply that Discord sends when an app connects.
#[derive(Debug, Clone, PartialEq)]
pub struct Me {
    pub name: String,            // display name, or the username when there is none
    pub username: String,
    pub avatar: String,          // image URL, the default avatar when the user has none
    pub banner: Option<String>,  // image URL, when the user has a banner
    pub banner_color: Option<[u8; 3]>,
}

/// Connects and handshakes like `DiscordIpc::connect`, but keeps the READY reply that the crate discards.
fn handshake(app_id: &str) -> Result<(DiscordIpcClient, Option<Me>), String> {
    let mut c = DiscordIpcClient::new(app_id);
    c.connect_ipc().map_err(|e| e.to_string())?;
    c.send(serde_json::json!({ "v": 1, "client_id": app_id }), 0).map_err(|e| e.to_string())?;
    let (_, ready) = c.recv().map_err(|e| e.to_string())?;
    Ok((c, me_from_ready(&ready)))
}

/// Reads the user out of a READY reply. Missing fields give `None`, so the preview falls back to its placeholder.
pub fn me_from_ready(ready: &serde_json::Value) -> Option<Me> {
    let u = &ready["data"]["user"];
    let id = u["id"].as_str()?;
    let username = u["username"].as_str()?.to_string();
    let name = u["global_name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&username).to_string();
    let avatar = match u["avatar"].as_str() {
        Some(hash) => format!("https://cdn.discordapp.com/avatars/{id}/{hash}.png"),
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", default_avatar(id)),
    };
    let banner = u["banner"].as_str().map(|b| format!("https://cdn.discordapp.com/banners/{id}/{b}.png"));
    let banner_color = u["banner_color"].as_str().and_then(parse_hex);
    Some(Me { name, username, avatar, banner, banner_color })
}

/// Discord's default avatar index for users without one: the user ID shifted right 22 bits, modulo 6.
fn default_avatar(id: &str) -> u64 {
    id.parse::<u64>().map_or(0, |n| (n >> 22) % 6)
}

/// `#rrggbb` to bytes.
fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    Some([u8::from_str_radix(&s[0..2], 16).ok()?, u8::from_str_radix(&s[2..4], 16).ok()?, u8::from_str_radix(&s[4..6], 16).ok()?])
}

/// Live connection to Discord, plus what it currently shows.
pub struct Presence {
    client: Option<DiscordIpcClient>,
    default_app: String,        // the app for statuses that do not name one
    connected: Option<String>, // the app the open connection is for
    shown: Option<Shown>,
    pub user: Option<Me>, // from the last connection, kept while Discord is closed
}

impl Presence {
    pub fn new(app_id: &str) -> Presence {
        Presence { client: None, default_app: app_id.into(), connected: None, shown: None, user: None }
    }

    /// Clears the status. Best effort: a Discord that is not running has nothing to clear.
    pub fn clear(&mut self) -> Result<(), String> {
        let result = match self.client.as_mut() {
            Some(c) => c.clear_activity().map_err(|e| e.to_string()),
            None => Ok(()),
        };
        if result.is_err() {
            self.client = None;
        }
        self.shown = None;
        result
    }

    /// Brings Discord in line with what should show now. Connects lazily and retries on every check.
    pub fn sync(&mut self, card: Option<&Card>, next: Option<Shown>, lookup_pending: bool, waited_ms: u64, now_ms: i64) -> Result<Step, String> {
        let step = decide(self.shown.as_ref(), next.as_ref(), lookup_pending, waited_ms);
        if step != Step::Send {
            // the READY reply says who is logged in, so connect once for it even while there is nothing to send
            if self.user.is_none() && self.client.is_none() {
                self.connect(self.default_app.clone())?;
            }
            return Ok(step);
        }
        let result = self.send(card, now_ms);
        match result {
            Ok(()) => {
                self.shown = next;
                Ok(Step::Send)
            }
            Err(e) => {
                // dropped, so the next check connects again and sends the status in full
                self.client = None;
                self.shown = None;
                Err(e)
            }
        }
    }

    fn connect(&mut self, app: String) -> Result<(), String> {
        let (c, me) = handshake(&app)?;
        self.client = Some(c);
        self.connected = Some(app);
        self.user = me;
        Ok(())
    }

    fn send(&mut self, card: Option<&Card>, now_ms: i64) -> Result<(), String> {
        // a saved status can name its own application, which needs its own connection
        let app = card.and_then(|c| c.extras.as_ref()).map_or_else(|| self.default_app.clone(), |extras| extras.app_id.clone());
        if self.connected.as_deref() != Some(app.as_str()) {
            self.client = None;
        }
        if self.client.is_none() {
            self.connect(app)?;
        }
        let client = self.client.as_mut().expect("connected above");
        match card {
            Some(card) => client.set_activity(activity(card, now_ms)),
            None => client.clear_activity(),
        }
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    const NOW: i64 = 1_800_000_000_000;

    #[test]
    fn me_from_ready_uses_display_name_and_falls_back_to_defaults() {
        let with_avatar = serde_json::json!({"data": {"user": {"id": "497336267252432897", "username": "elzestia", "global_name": "! ElZestia", "avatar": "a_5599", "banner": null}}});
        let me = me_from_ready(&with_avatar).unwrap();
        assert_eq!(me.name, "! ElZestia");
        assert_eq!(me.avatar, "https://cdn.discordapp.com/avatars/497336267252432897/a_5599.png");
        assert_eq!(me.banner, None);

        // no global name, no avatar, a banner colour: the username and default avatar are used
        let bare = serde_json::json!({"data": {"user": {"id": "497336267252432897", "username": "sdo", "global_name": null, "avatar": null, "banner_color": "#5865f2"}}});
        let me = me_from_ready(&bare).unwrap();
        assert_eq!(me.name, "sdo");
        assert_eq!(me.avatar, "https://cdn.discordapp.com/embed/avatars/".to_string() + &default_avatar("497336267252432897").to_string() + ".png");
        assert_eq!(me.banner_color, Some([0x58, 0x65, 0xF2]));
        assert_eq!(me_from_ready(&serde_json::json!({"data": {}})), None);
    }

    /// Connects to the running Discord and prints what the READY reply gives for the logged-in user.
    /// Needs Discord open.
    #[test]
    #[ignore = "needs the Discord desktop app open"]
    fn live_profile() {
        let (_, raw) = {
            let mut c = DiscordIpcClient::new(crate::discord::link::APP_ID);
            c.connect_ipc().unwrap();
            c.send(serde_json::json!({ "v": 1, "client_id": c.client_id.clone() }), 0).unwrap();
            c.recv().unwrap()
        };
        println!("RAW_USER {}", raw["data"]["user"]);
        println!("ME {:?}", me_from_ready(&raw));
        assert!(me_from_ready(&raw).is_some());
    }

    /// Only connects; sends no status. Needs Discord open.
    #[test]
    #[ignore = "needs the Discord desktop app open"]
    fn live_profile_is_known_while_nothing_plays() {
        let mut p = Presence::new(crate::discord::link::APP_ID);
        assert_eq!(p.sync(None, None, false, 0, NOW), Ok(Step::Skip));
        assert!(p.user.is_some());
    }

    fn card() -> Card {
        Card {
            lines: ["Getting Older".into(), "Billie Eilish".into(), "on Happier Than Ever".into()],
            under: Under::Second,
            under_text: "Billie Eilish".into(),
            link: Some((0, "https://music.apple.com/x".into())),
            buttons: vec![("Play on Apple Music".into(), "https://music.apple.com/x".into())],
            large_image: Some("https://img/512.jpg".into()),
            paused: false,
            position: 134.0,
            duration: 244.0,
            progress_bar: true,
            source: crate::presence::Service { name: "Apple Music".into(), video: false, icon: "https://www.google.com/s2/favicons?domain=music.apple.com&sz=128".into() },
            extras: None,
        }
    }

    fn json(c: &Card) -> serde_json::Value {
        serde_json::to_value(activity(c, NOW)).unwrap()
    }

    fn shown(key: &str, start_ms: i64, paused: bool, settings: Settings, cover: Option<&str>) -> Shown {
        Shown { key: key.into(), settings, large_image: cover.map(String::from), paused, start_ms }
    }

    #[test]
    fn maps_card_fields_onto_the_activity() {
        let v = json(&card());
        assert_eq!(v["type"], 2);
        assert_eq!(v["details"], "Getting Older");
        assert_eq!(v["state"], "Billie Eilish");
        assert_eq!(v["status_display_type"], 1); // State
        assert_eq!(v["details_url"], "https://music.apple.com/x");
        assert!(v.get("state_url").is_none());
        assert_eq!(v["assets"]["large_image"], "https://img/512.jpg");
        assert_eq!(v["assets"]["large_text"], "on Happier Than Ever");
        assert_eq!(v["buttons"][0]["label"], "Play on Apple Music");
        assert_eq!(v["buttons"][0]["url"], "https://music.apple.com/x");
    }

    #[test]
    fn link_on_second_line_uses_state_url() {
        let mut c = card();
        c.link = Some((1, "https://music.apple.com/x".into()));
        let v = json(&c);
        assert_eq!(v["state_url"], "https://music.apple.com/x");
        assert!(v.get("details_url").is_none());
    }

    #[test]
    fn after_listening_to_maps_to_status_display_type() {
        let mut c = card();
        c.under = Under::First;
        assert_eq!(json(&c)["status_display_type"], 2); // Details
        c.under = Under::App;
        assert_eq!(json(&c)["status_display_type"], 0); // Name
    }

    #[test]
    fn youtube_video_is_watching_and_music_is_listening() {
        let mut c = card();
        assert_eq!(json(&c)["type"], 2); // Listening
        c.source.video = true;
        assert_eq!(json(&c)["type"], 3); // Watching
    }

    #[test]
    fn paused_keep_marks_small_text_and_drops_timestamps() {
        let mut c = card();
        c.paused = true;
        let v = json(&c);
        assert_eq!(v["assets"]["small_image"], "https://www.google.com/s2/favicons?domain=music.apple.com&sz=128");
        assert_eq!(v["assets"]["small_text"], "Paused, Apple Music");
        assert!(v.get("timestamps").is_none());
    }

    #[test]
    fn timestamps_are_milliseconds_and_end_only_with_progress_bar() {
        let v = json(&card());
        assert_eq!(v["timestamps"]["start"], NOW - 134_000);
        assert_eq!(v["timestamps"]["end"], NOW - 134_000 + 244_000);
        let mut c = card();
        c.progress_bar = false;
        let v = json(&c);
        assert_eq!(v["timestamps"]["start"], NOW - 134_000);
        assert!(v["timestamps"].get("end").is_none());
    }

    #[test]
    fn long_title_is_cut_to_128_characters_with_ellipsis() {
        let mut c = card();
        c.lines[0] = "a".repeat(200);
        let d = json(&c)["details"].as_str().unwrap().to_string();
        assert_eq!(d.chars().count(), 128);
        assert!(d.ends_with('…'));
    }

    #[test]
    fn one_character_title_is_padded_with_zero_width_space() {
        let mut c = card();
        c.lines[0] = "X".into();
        assert_eq!(json(&c)["details"], "X\u{200B}");
        assert_eq!(fit("X"), Some("X\u{200B}".into()));
        assert_eq!(fit("Hello"), Some("Hello".into()));
        assert_eq!(fit(""), None);
    }

    #[test]
    fn empty_lines_are_left_out() {
        let mut c = card();
        c.lines[1] = String::new();
        c.lines[2] = String::new();
        let v = json(&c);
        assert!(v.get("state").is_none());
        assert!(v["assets"].get("large_text").is_none());
    }

    #[test]
    fn same_song_sends_nothing() {
        let a = shown("k", 1_000, false, Settings::default(), Some("c"));
        let b = shown("k", 2_000, false, Settings::default(), Some("c"));
        assert_eq!(decide(Some(&a), Some(&b), false, 0), Step::Skip);
    }

    #[test]
    fn seek_of_30_seconds_sends_once() {
        let a = shown("k", 1_000, false, Settings::default(), Some("c"));
        let b = shown("k", 31_000, false, Settings::default(), Some("c"));
        assert_eq!(decide(Some(&a), Some(&b), false, 0), Step::Send);
    }

    #[test]
    fn settings_change_sends() {
        let a = shown("k", 1_000, false, Settings::default(), Some("c"));
        let changed = Settings { progress_bar: false, ..Settings::default() };
        let b = shown("k", 1_000, false, changed, Some("c"));
        assert_eq!(decide(Some(&a), Some(&b), false, 0), Step::Send);
    }

    #[test]
    fn pause_and_cover_changes_send() {
        let a = shown("k", 1_000, false, Settings::default(), Some("c"));
        assert_eq!(decide(Some(&a), Some(&shown("k", 1_000, true, Settings::default(), Some("c"))), false, 0), Step::Send);
        assert_eq!(decide(Some(&a), Some(&shown("k", 1_000, false, Settings::default(), Some("d"))), false, 0), Step::Send);
    }

    #[test]
    fn new_track_waits_for_lookup_but_no_longer_than_3_seconds() {
        let a = shown("k", 1_000, false, Settings::default(), None);
        let b = shown("other", 1_000, false, Settings::default(), None);
        assert_eq!(decide(Some(&a), Some(&b), true, 0), Step::Wait);
        assert_eq!(decide(Some(&a), Some(&b), true, 2_999), Step::Wait);
        assert_eq!(decide(Some(&a), Some(&b), true, 3_000), Step::Send, "lookup timed out");
    }

    #[test]
    fn clearing_sends_once_then_nothing() {
        let a = shown("k", 1_000, false, Settings::default(), Some("c"));
        assert_eq!(decide(Some(&a), None, false, 0), Step::Send);
        assert_eq!(decide(None, None, false, 0), Step::Skip);
    }
}
