//! What is playing and its cover: polling, the iTunes lookup, the downloaded art and the window backdrop fade.

use crate::cover::{self, Lookup};
use crate::settings::Settings;
use crate::source::{self, Track};
use crate::ui_main::Backdrop;
use crate::{browser, color, logs};
use iced::widget::image::Handle;
use iced::{Subscription, Task, time, window};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const FADE: Duration = Duration::from_millis(300);
const POLL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub enum Msg {
    Tick,
    Polled(Option<Track>),
    Found { key: String, query: (String, String, String), lookup: Lookup, bytes: Option<Vec<u8>> },
    /// A cover downloaded again for a track whose first download did not keep a picture.
    Picture { key: String, bytes: Option<Vec<u8>> },
    /// The portrait of a Dota 2 hero.
    Hero { name: String, bytes: Option<Vec<u8>> },
    Frame(Instant),
}

#[derive(Clone)]
pub struct Art {
    pub handle: Handle,   // the cover, for the track card
    pub backdrop: Handle, // the blurred cover behind the window
    pub scrim: f32,
}

/// The hero of the match on show, and its portrait once downloaded.
struct Hero {
    name: String, // empty in the main menu and before a pick, when the game's icon is shown
    art: Option<Art>,
    retry_at: Instant,
}

/// A cover as the window draws it, with its blurred backdrop. A picture that cannot be read is logged.
fn make_art(bytes: Vec<u8>) -> Option<Art> {
    match image::load_from_memory(&bytes) {
        Ok(img) => {
            let (blurred, scrim) = color::backdrop(&img.to_rgba8());
            let backdrop = Handle::from_rgba(blurred.width(), blurred.height(), blurred.into_raw());
            Some(Art { handle: Handle::from_bytes(bytes), backdrop, scrim })
        }
        Err(e) => {
            logs::push(&format!("Cover could not be read: {e}"));
            None
        }
    }
}

/// The middle square of a wide picture, as Discord crops it. The software renderer would draw the rest past the frame.
fn square(bytes: Vec<u8>) -> Option<Vec<u8>> {
    let img = image::load_from_memory(&bytes).map_err(|e| logs::push(&format!("Hero picture could not be read: {e}"))).ok()?;
    let side = img.width().min(img.height());
    let mut out = std::io::Cursor::new(Vec::new());
    img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side).write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

pub struct Player {
    http: reqwest::Client,
    region: Option<String>,
    cache: cover::Cache,
    art: HashMap<String, Art>,          // track key -> cover image and its blurred backdrop
    pending: Option<(String, Instant)>, // track key and start of its running lookup
    art_retry_at: Option<Instant>,      // when a missing cover may be downloaded again
    hero: Option<Hero>, // set while a Dota 2 match is on show; its portrait then owns the backdrop
    track: Option<Track>,
    polled_at: Instant,
    back_from: Option<Art>, // the backdrop fading out, None = plain plum
    back_to: Option<Art>,   // the backdrop the window is moving to, None = plain plum
    fade_start: Option<Instant>,
}

/// A playing browser track wins; otherwise Apple Music; otherwise a paused browser track.
fn pick_track(ignore_desktop: bool, disabled_sites: &[String]) -> Option<Track> {
    let web = || browser::now_playing(disabled_sites);
    if ignore_desktop {
        return web();
    }
    web().filter(|t| !t.paused).or_else(source::now_playing).or_else(web)
}

/// Downloads a cover the window can draw. The browser's artwork may be AVIF, which this build cannot decode,
/// so when it cannot be read the video's JPEG thumbnail is tried instead.
async fn download_cover(client: reqwest::Client, url: String, fallback: Option<String>) -> Option<Vec<u8>> {
    if let Some(bytes) = cover::fetch_bytes(client.clone(), url).await {
        match image::load_from_memory(&bytes) {
            Ok(_) => return Some(bytes),
            Err(e) => logs::push(&format!("Browser artwork not readable ({e}), trying the video thumbnail")),
        }
    }
    cover::fetch_bytes(client, fallback?).await
}

/// What a YouTube page gives Discord: its artwork, or the video's thumbnail when the artwork is missing or from an untrusted host.
fn page_lookup(p: &browser::Playing) -> Lookup {
    Lookup {
        cover: Some(p.thumbnail.clone()).filter(|t| !t.is_empty()).or_else(|| browser::video_thumbnail(&p.url)),
        link: (!p.url.is_empty()).then(|| p.url.clone()),
    }
}

impl Player {
    pub fn new(http: reqwest::Client) -> Player {
        Player {
            http,
            region: cover::system_region(),
            cache: cover::Cache::default(),
            art: HashMap::new(),
            pending: None,
            art_retry_at: None,
            hero: None,
            track: None,
            polled_at: Instant::now(),
            back_from: None,
            back_to: None,
            fade_start: None,
        }
    }

    pub fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    pub fn subscription(&self) -> Subscription<Msg> {
        let mut subs = vec![time::every(POLL).map(|_| Msg::Tick)];
        if self.fade_start.is_some() {
            subs.push(window::frames().map(Msg::Frame));
        }
        Subscription::batch(subs)
    }

    pub fn update(&mut self, msg: Msg, settings: &Settings) -> Task<Msg> {
        match msg {
            // osascript / WinRT calls block, so keep them off the UI thread
            Msg::Tick => {
                let (ignore_desktop, disabled) = (settings.ignore_desktop, settings.disabled_sites.clone());
                Task::perform(async move { tokio::task::spawn_blocking(move || pick_track(ignore_desktop, &disabled)).await.ok().flatten() }, Msg::Polled)
            }
            Msg::Polled(track) => self.on_polled(track, settings),
            Msg::Found { key, query, lookup, bytes } => {
                let (store, artist, title) = query;
                logs::push(&format!("Cover for {title}: {} (picture {})", lookup.cover.as_deref().unwrap_or("none"), if bytes.is_some() { "downloaded" } else { "missing" }));
                self.cache.finish(&store, &artist, &title, lookup);
                if self.pending.as_ref().is_some_and(|(k, _)| *k == key) {
                    self.pending = None;
                }
                self.keep_art(&key, bytes);
                self.show_current_art(&key);
                Task::none()
            }
            Msg::Picture { key, bytes } => {
                self.keep_art(&key, bytes);
                self.show_current_art(&key);
                Task::none()
            }
            Msg::Hero { name, bytes } => {
                // a portrait for a hero we have since moved on from is dropped
                if let Some(h) = self.hero.as_mut().filter(|h| h.name == name)
                    && let Some(art) = bytes.and_then(square).and_then(make_art)
                {
                    h.art = Some(art.clone());
                    self.show_backdrop(Some(art));
                }
                Task::none()
            }
            Msg::Frame(now) => {
                if self.fade_start.is_some_and(|s| now.duration_since(s) >= FADE) {
                    self.fade_start = None;
                    self.back_from = None; // the new backdrop is fully in, so the old one can go
                }
                Task::none()
            }
        }
    }

    /// Follows the match on show: fetches the hero's portrait, and gives the backdrop back when the match ends.
    pub fn sync_hero(&mut self, hero: Option<&str>) -> Task<Msg> {
        let now = Instant::now();
        if self.hero.as_ref().map(|h| h.name.as_str()) != hero {
            self.hero = hero.map(|name| Hero { name: name.into(), art: None, retry_at: now });
            let art = if hero.is_some() { None } else { self.track.as_ref().and_then(|t| self.art_for(t)).cloned() };
            self.show_backdrop(art);
        }
        let Some(h) = self.hero.as_mut().filter(|h| h.art.is_none() && h.retry_at <= now) else { return Task::none() };
        h.retry_at = now + Duration::from_secs(15);
        let name = h.name.clone();
        Task::perform(cover::fetch_bytes(self.http.clone(), crate::dota::hero_image(&name)), move |bytes| Msg::Hero { name: name.clone(), bytes })
    }

    pub fn hero_art(&self) -> Option<&Art> {
        self.hero.as_ref()?.art.as_ref()
    }

    /// The store changed, so every remembered lookup and cover is stale.
    pub fn store_changed(&mut self, settings: &Settings) -> Task<Msg> {
        self.cache.clear();
        self.art.clear();
        self.start_lookup(settings)
    }

    // ---- what the rest of the app reads ----------------------------------------------------

    /// The track with its position moved on to now, so Discord's start time stays put between polls.
    pub fn live_track(&self) -> Option<Track> {
        let mut t = self.track.clone()?;
        if !t.paused && t.duration > 0.0 {
            t.position = (t.position + self.polled_at.elapsed().as_secs_f64()).min(t.duration);
        }
        Some(t)
    }

    pub fn lookup_for(&self, t: &Track, settings: &Settings) -> Lookup {
        self.cache.get(&self.store(settings), &t.artist, &t.title).cloned().unwrap_or_default()
    }

    /// The lookup Discord should see: a cover counts only once its picture was downloaded and read, so a broken one falls back to the app icon.
    /// shortcut: Discord fetches the URL itself, so a picture we read but Discord cannot load still shows broken.
    pub fn shown_lookup(&self, t: &Track, settings: &Settings) -> Lookup {
        let mut lookup = self.lookup_for(t, settings);
        if self.art_for(t).is_none() {
            lookup.cover = None;
        }
        lookup
    }

    /// How many milliseconds the cover lookup of this track has been running, `None` when it is not running.
    pub fn lookup_wait(&self, t: &Track) -> Option<u64> {
        self.pending.as_ref().filter(|(key, _)| *key == t.key()).map(|(_, at)| at.elapsed().as_millis() as u64)
    }

    pub fn art_for(&self, t: &Track) -> Option<&Art> {
        self.art.get(&t.key())
    }

    /// The backdrop for the main window right now, with the fade worked out.
    pub fn backdrop(&self) -> Backdrop {
        let t = self.fade_t(Instant::now());
        Backdrop {
            from: self.back_from.as_ref().map(|a| a.backdrop.clone()),
            to: self.back_to.as_ref().map(|a| a.backdrop.clone()),
            t,
            scrim: self.scrim_now(t),
        }
    }

    // ---- polling and lookup ----------------------------------------------------------------

    fn store(&self, settings: &Settings) -> String {
        cover::resolve_store(&settings.store, self.region.as_deref())
    }

    fn on_polled(&mut self, track: Option<Track>, settings: &Settings) -> Task<Msg> {
        let changed = track.as_ref().map(Track::key) != self.track.as_ref().map(Track::key);
        if changed && let Some(t) = &track {
            logs::push(&format!("Now playing: {} — {}", t.title, t.artist));
        }
        self.track = track;
        self.polled_at = Instant::now();
        if changed { self.start_lookup(settings) } else { self.retry_art(settings) }
    }

    /// A track whose cover was looked up but never kept gets its picture downloaded again, at most every 15 seconds.
    fn retry_art(&mut self, settings: &Settings) -> Task<Msg> {
        let Some(t) = self.track.clone() else { return Task::none() };
        let key = t.key();
        if self.art.contains_key(&key) || self.art_retry_at.is_some_and(|at| at > Instant::now()) {
            return Task::none();
        }
        let Some(url) = self.lookup_for(&t, settings).cover else { return Task::none() };
        let fallback = browser::page_for(&t.title).and_then(|p| browser::video_thumbnail(&p.url));
        self.art_retry_at = Some(Instant::now() + Duration::from_secs(15));
        let client = self.http.clone();
        Task::perform(async move { download_cover(client, url, fallback).await }, move |bytes| Msg::Picture { key: key.clone(), bytes })
    }

    fn start_lookup(&mut self, settings: &Settings) -> Task<Msg> {
        let Some(t) = self.track.clone() else {
            self.show_track_backdrop(None);
            return Task::none();
        };
        let key = t.key();
        if let Some(art) = self.art.get(&key).cloned() {
            self.show_track_backdrop(Some(art));
            return Task::none();
        }
        self.show_track_backdrop(None);
        let store = self.store(settings);
        // false when this song was already looked up (found or not) or is being looked up now
        if !self.cache.begin(&store, &t.artist, &t.title) {
            // looked up before, but no picture was kept (the download or decode failed): try the picture again
            let found = self.lookup_for(&t, settings).cover;
            logs::push(&format!("Cover looked up before for {}: {}", t.title, found.as_deref().unwrap_or("none")));
            let Some(url) = found else { return Task::none() };
            let client = self.http.clone();
            return Task::perform(cover::fetch_bytes(client, url), move |bytes| Msg::Picture { key: key.clone(), bytes });
        }
        self.pending = Some((key.clone(), Instant::now()));
        let client = self.http.clone();
        let query = (store.clone(), t.artist.clone(), t.title.clone());
        // a YouTube track uses its own thumbnail and video page; only other tracks search iTunes
        let page = browser::page_for(&t.title);
        let fallback = page.as_ref().and_then(|p| browser::video_thumbnail(&p.url));
        Task::perform(
            async move {
                let lookup = match page {
                    Some(p) => page_lookup(&p),
                    None => cover::lookup(client.clone(), t.artist, t.album, t.title, store).await,
                };
                let bytes = match &lookup.cover {
                    Some(url) => download_cover(client, url.clone(), fallback).await,
                    None => None,
                };
                (lookup, bytes)
            },
            move |(lookup, bytes)| Msg::Found { key: key.clone(), query: query.clone(), lookup, bytes },
        )
    }

    /// Keeps a downloaded cover for the window and the preview. A picture that cannot be read is logged and dropped.
    fn keep_art(&mut self, key: &str, bytes: Option<Vec<u8>>) {
        let Some(bytes) = bytes else { return };
        // only the playing track's art is kept: each entry is ~2 MB (cover + blurred backdrop + iced's decoded copy),
        // so keeping every track ever played grew without limit. A replay fetches the picture again from the cached lookup.
        if self.track.as_ref().map(Track::key).as_deref() != Some(key) {
            return;
        }
        self.art.clear();
        if let Some(art) = make_art(bytes) {
            self.art.insert(key.to_string(), art);
        }
    }

    /// Shows the cover of `key` in the window, if that track is still the one playing.
    fn show_current_art(&mut self, key: &str) {
        if self.track.as_ref().map(Track::key).as_deref() == Some(key) {
            let art = self.art.get(key).cloned();
            self.show_track_backdrop(art);
        }
    }

    // ---- main window backdrop fade -----------------------------------------------------------

    /// Fade progress from 0 to 1, or 1 when no fade is running.
    fn fade_t(&self, now: Instant) -> f32 {
        self.fade_start.map_or(1.0, |s| (now.duration_since(s).as_secs_f32() / FADE.as_secs_f32()).clamp(0.0, 1.0))
    }

    /// The scrim over the window: blends between the two covers' scrims, and grows from nothing when plain plum fades in.
    fn scrim_now(&self, t: f32) -> f32 {
        let to = self.back_to.as_ref().map_or(0.0, |a| a.scrim);
        match &self.back_from {
            Some(from) => from.scrim + (to - from.scrim) * t,
            None => to * t,
        }
    }

    /// A track's backdrop, held back while a match is on show.
    fn show_track_backdrop(&mut self, target: Option<Art>) {
        if self.hero.is_none() {
            self.show_backdrop(target);
        }
    }

    /// Fades to a new backdrop (None = plain plum). The one showing now fades out underneath.
    /// shortcut: if a fade is interrupted, the fade-out starts from the target it was heading to, not the half-faded mix.
    fn show_backdrop(&mut self, target: Option<Art>) {
        self.back_from = self.back_to.take();
        self.back_to = target;
        self.fade_start = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art(scrim: f32) -> Art {
        Art { handle: Handle::from_rgba(1, 1, vec![0u8; 4]), backdrop: Handle::from_rgba(1, 1, vec![0u8; 4]), scrim }
    }

    #[test]
    fn a_wide_portrait_becomes_square() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(256, 144).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let out = image::load_from_memory(&square(png.into_inner()).unwrap()).unwrap();
        assert_eq!((out.width(), out.height()), (144, 144));
        assert!(square(b"not a picture".to_vec()).is_none());
    }

    #[test]
    fn a_match_holds_the_backdrop_until_it_ends() {
        let mut p = Player::new(reqwest::Client::new());
        let _ = p.sync_hero(Some("axe"));
        p.hero.as_mut().unwrap().art = Some(art(0.7));
        p.show_backdrop(Some(art(0.7)));
        p.show_track_backdrop(Some(art(0.2)));
        assert_eq!(p.back_to.as_ref().unwrap().scrim, 0.7, "a song starting does not replace the hero");
        let _ = p.sync_hero(None);
        assert!(p.hero_art().is_none() && p.back_to.is_none());
    }

    #[test]
    fn a_fade_ends_after_its_time_and_drops_the_old_backdrop() {
        let mut p = Player::new(reqwest::Client::new());
        p.show_backdrop(Some(art(0.5)));
        p.show_backdrop(None); // the cover is now the one fading out
        assert!(p.fade_start.is_some() && p.back_from.is_some());
        let _ = p.update(Msg::Frame(Instant::now() + FADE * 2), &Settings::default());
        assert!(p.fade_start.is_none() && p.back_from.is_none());
    }

    #[test]
    fn the_scrim_blends_between_covers_and_grows_in_from_plum() {
        let mut p = Player::new(reqwest::Client::new());
        p.show_backdrop(Some(art(0.5)));
        assert_eq!(p.scrim_now(0.0), 0.0, "plum fading to a cover starts with no scrim");
        assert_eq!(p.scrim_now(1.0), 0.5);
        p.show_backdrop(Some(art(0.3)));
        assert!((p.scrim_now(0.5) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn a_youtube_page_without_artwork_falls_back_to_the_video_thumbnail() {
        let track = Track { title: "A".into(), artist: "B".into(), album: "C".into(), duration: 10.0, position: 0.0, paused: false };
        let page = |thumbnail: &str| browser::Playing { track: track.clone(), thumbnail: thumbnail.into(), url: "https://music.youtube.com/watch?v=abc".into(), source: String::new() };
        assert_eq!(page_lookup(&page("https://lh3.googleusercontent.com/x")).cover.as_deref(), Some("https://lh3.googleusercontent.com/x"));
        assert_eq!(page_lookup(&page("")).cover.as_deref(), Some("https://i.ytimg.com/vi/abc/hqdefault.jpg"));
    }

    #[test]
    fn a_cover_without_a_picture_is_not_shown_to_discord() {
        let song = Track { title: "A".into(), artist: "B".into(), album: "C".into(), duration: 10.0, position: 0.0, paused: false };
        let s = Settings { store: "us".into(), ..Settings::default() };
        let mut p = Player::new(reqwest::Client::new());
        p.track = Some(song.clone());
        p.cache.finish("us", &song.artist, &song.title, Lookup { cover: Some("https://x/512x512bb.jpg".into()), link: None });
        assert_eq!(p.shown_lookup(&song, &s).cover, None, "the picture failed, so the app icon shows");
        p.art.insert(song.key(), art(0.5));
        assert_eq!(p.shown_lookup(&song, &s).cover.as_deref(), Some("https://x/512x512bb.jpg"));
    }

    #[test]
    fn only_the_playing_tracks_art_is_kept() {
        let mut png = Vec::new();
        image::RgbaImage::new(2, 2).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let song = |title: &str| Track { title: title.into(), artist: "B".into(), album: "C".into(), duration: 10.0, position: 0.0, paused: false };
        let mut p = Player::new(reqwest::Client::new());
        for t in ["one", "two", "three"] {
            p.track = Some(song(t));
            p.keep_art(&song(t).key(), Some(png.clone()));
        }
        p.keep_art(&song("one").key(), Some(png.clone())); // a late download for an old track
        assert_eq!(p.art.len(), 1);
        assert!(p.art_for(&song("three")).is_some());
    }

    #[test]
    fn a_lookup_wait_is_reported_only_for_the_track_being_looked_up() {
        let mut p = Player::new(reqwest::Client::new());
        let song = Track { title: "A".into(), artist: "B".into(), album: "C".into(), duration: 10.0, position: 0.0, paused: false };
        assert_eq!(p.lookup_wait(&song), None);
        p.pending = Some((song.key(), Instant::now()));
        assert!(p.lookup_wait(&song).is_some());
        assert_eq!(p.lookup_wait(&Track { title: "other".into(), ..song }), None);
    }
}
