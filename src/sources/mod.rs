//! Everything Murmur can follow, and what the rest of the app needs to know about each source.
//!
//! | Kind | Lives in | Listed in |
//! | :-- | :-- | :-- |
//! | Desktop app | a folder in `desktop/` | `desktop::APPS` |
//! | Website | a file in `browser/sites/`, plus its reader in `browser-extension/sites/` | `browser::SITES` |
//! | Game | a folder in `games/` | `games::GAMES` |
//!
//! Names, icons, buttons, the Sources list and the on/off switch all follow from those lists.
//! A game also has a card and a page of its own, so it is wired into `app.rs`, `discord/link.rs` and `ui/settings`.

pub mod browser;
pub mod desktop;
pub mod games;

use crate::presence::Service;
use desktop::apple_music;

/// What is playing, whichever source it comes from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64, // seconds
    pub position: f64, // seconds
    pub paused: bool,
    pub source: &'static str, // the key of the source it plays from; empty for a card's stand-in track
}

impl Track {
    /// Identity of a song: the same song reports the same key whatever its position.
    pub fn key(&self) -> String {
        format!("{}\0{}\0{}", self.title, self.artist, self.album)
    }
}

/// How a source that plays tracks is named and shown.
#[derive(Debug)]
pub struct Info {
    pub key: &'static str,     // kept in the settings file, so it never changes
    pub name: &'static str,    // in Settings
    pub service: &'static str, // on the card
    pub video: bool,           // "Watching" instead of "Listening to"
    pub domain: &'static str,  // whose favicon is the small image
    pub links: &'static [&'static str], // the start of the links the play button opens
    pub play_label: &'static str,
}

impl Info {
    pub fn service(&self) -> Service {
        Service { name: self.service.into(), video: self.video, icon: format!("https://www.google.com/s2/favicons?domain={}&sz=128", self.domain) }
    }
}

/// Every source that plays tracks: the desktop apps, then the sites.
pub fn tracks() -> impl Iterator<Item = &'static Info> {
    desktop::APPS.iter().map(|a| a.info).chain(browser::SITES.iter().map(|s| &s.info))
}

/// The key and name of every source, games included.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    tracks().map(|i| (i.key, i.name)).chain(games::GAMES.iter().copied())
}

/// The track source with this key; Apple Music for any other.
pub fn info(key: &str) -> &'static Info {
    tracks().find(|i| i.key == key).unwrap_or(&apple_music::INFO)
}

/// The button names the service its link opens: a YouTube link gets a YouTube button.
pub fn play_label(url: &str) -> &'static str {
    tracks().find(|i| i.links.iter().any(|l| url.starts_with(l))).unwrap_or(&apple_music::INFO).play_label
}

/// What plays now, leaving out the source keys in `off`.
/// A playing browser track wins; otherwise a desktop app; otherwise a paused browser track.
pub fn now_playing(off: &[&str]) -> Option<Track> {
    let web = || browser::now_playing(off);
    let app = || desktop::APPS.iter().filter(|a| !off.contains(&a.info.key)).find_map(|a| (a.now_playing)());
    web().filter(|t| !t.paused).or_else(app).or_else(web)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_source_has_a_key_of_its_own() {
        let mut keys: Vec<_> = all().map(|(key, _)| key).collect();
        let total = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), total);
        assert!(tracks().all(|i| std::ptr::eq(info(i.key), i)), "each key finds its own source");
    }

    /// These keys are in people's settings files. A renamed one silently drops their choices.
    #[test]
    fn saved_keys_stay_the_same() {
        let keys: Vec<_> = all().map(|(key, _)| key).collect();
        for key in ["apple-music", "youtube", "youtube-music", "crunchyroll", "netflix", "prime-video", "dota2", "star-citizen"] {
            assert!(keys.contains(&key), "{key}");
        }
    }

    #[test]
    fn the_play_button_names_the_service_it_opens() {
        assert_eq!(play_label("https://music.youtube.com/watch?v=a"), "Play on YouTube Music");
        assert_eq!(play_label("https://www.youtube.com/watch?v=a"), "Play on YouTube");
        assert_eq!(play_label("https://youtube.com/watch?v=a"), "Play on YouTube");
        assert_eq!(play_label("https://music.apple.com/us/album/x/1?i=2"), "Play on Apple Music");
        assert_eq!(play_label("https://www.netflix.com/watch/1"), "Watch on Netflix");
        assert_eq!(play_label("https://www.primevideo.com/detail/1"), "Watch on Prime Video");
        assert_eq!(play_label("https://www.crunchyroll.com/watch/a/b"), "Watch on Crunchyroll");
        assert_eq!(play_label("https://example.com/"), "Play on Apple Music");
    }
}
