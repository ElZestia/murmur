//! The Discord side: the connection and what it shows, the logged-in profile and the built-in app.

use crate::browser;
use crate::discord::{Me, Presence, Shown};
use crate::dota;
use crate::logs;
use crate::player::Player;
use crate::presence::{self, AppCheck, AppInfo};
use crate::settings::Settings;
use crate::cover;
use iced::Task;
use iced::widget::image::Handle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The one Discord app the status is shown under.
pub const APP_ID: &str = "1582017061297848428";
const BUILTIN_NAME: &str = "Apple Music";
const RETRY: Duration = Duration::from_secs(5);
const AVATAR_RETRY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub enum Msg {
    BuiltinChecked(AppCheck),
    Profile { me: Me, avatar: Option<Vec<u8>> },
}

/// The logged-in Discord user, with the images fetched for the Settings preview.
pub struct Profile {
    pub me: Me,
    pub avatar: Option<Handle>,
    retry_at: Instant, // when a missing avatar may be fetched again
}

pub struct Link {
    presence: Presence,
    builtin: AppInfo, // the one app, with the name and icon Discord reports
    http: reqwest::Client,
    retry_at: Instant,
    pub profile: Option<Profile>, // the last Discord user seen, kept while Discord is closed
    pub down: bool,
    pub friends: Option<String>, // what Discord shows, such as "Listening to ...", None when nothing is sent
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

impl Link {
    pub fn new(http: reqwest::Client) -> (Link, Task<Msg>) {
        let builtin = AppInfo { id: APP_ID.into(), name: BUILTIN_NAME.into(), icon: None };
        let client = http.clone();
        let link = Link { presence: Presence::new(APP_ID), builtin, http, retry_at: Instant::now(), profile: None, down: false, friends: None };
        let check = Task::perform(async move { presence::check_app(&client, APP_ID).await }, Msg::BuiltinChecked);
        (link, check)
    }

    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::BuiltinChecked(AppCheck::Found(info)) => self.builtin.icon = info.icon,
            Msg::BuiltinChecked(_) => {}
            Msg::Profile { me, avatar } => {
                // a reply for a user we have since moved on from is dropped
                if let Some(p) = self.profile.as_mut().filter(|p| p.me == me) {
                    p.avatar = avatar.map(Handle::from_bytes);
                }
            }
        }
        Task::none()
    }

    /// Brings Discord in line with what is playing, and fetches the profile when a new user shows up.
    pub fn sync(&mut self, player: &Player, settings: &Settings, sharing: bool) -> Task<Msg> {
        self.sync_presence(player, settings, sharing);
        self.profile_task()
    }

    /// Clears the status on the way out. Best effort: a Discord that is not running has nothing to clear.
    pub fn quit(&mut self) {
        let _ = self.presence.clear();
    }

    /// Whether a song is currently on Discord, for the tray icon.
    pub fn showing(&self, sharing: bool) -> bool {
        sharing && !self.down && self.friends.is_some()
    }

    pub fn app_info(&self) -> AppInfo {
        self.builtin.clone()
    }

    fn sync_presence(&mut self, player: &Player, settings: &Settings, sharing: bool) {
        let live = player.live_track().filter(|_| sharing);
        // every track shows under the one app; the small image says which service it plays from
        let page = live.as_ref().and_then(|t| browser::page_for(&t.title));
        let source = presence::service(page.as_ref().map_or("music.apple.com", |p| p.source.as_str()));
        let own = settings.for_source(page.as_ref().map_or(crate::settings::DESKTOP, |p| browser::site_key(&p.source)));
        let settings = &own;
        let app = self.app_info();
        // a dropped connection waits before it tries again, so a closed Discord is not hammered
        if self.down && Instant::now() < self.retry_at {
            return;
        }
        let now = now_ms();
        // a saved status stands in for the track while it applies; its own track tells the sender when it changes
        // a running Dota match wins over both
        // the main menu waits until nothing else shows
        let look = settings.dota_look();
        let game = dota::live().filter(|m| sharing && !settings.ignore_dota && (look.menu || !m.is_menu()));
        let show = |m: &dota::Match| dota::show(m, &look, now);
        let dota = game.as_ref().filter(|m| !m.is_menu()).map(show);
        let (live, card) = match dota.or_else(|| presence::manual_show(settings, live.is_some(), now, &app)) {
            Some((track, card)) => (Some(track), Some(card)),
            None if live.is_none() && game.is_some() => game.as_ref().map(show).unzip(),
            None => {
                let card = live.as_ref().and_then(|t| presence::build(t, settings, &player.shown_lookup(t, settings), &app, &source));
                (live, card)
            }
        };
        let next = match (&live, &card) {
            (Some(t), Some(c)) => Some(Shown::new(t, settings, c, now)),
            _ => None,
        };
        let waited = live.as_ref().and_then(|t| player.lookup_wait(t));
        match self.presence.sync(card.as_ref(), next, waited.is_some(), waited.unwrap_or(0), now) {
            Ok(_) => {
                if self.down {
                    logs::push("Connected to Discord");
                }
                self.down = false;
                self.friends = card.map(|c| format!("{} {}", c.kind().verb(), c.under_text));
            }
            Err(e) => {
                if !self.down {
                    logs::push(&format!("Discord not reachable: {e}"));
                }
                self.down = true;
                self.friends = None;
                self.retry_at = Instant::now() + RETRY;
            }
        }
    }

    /// When a connection reports a user we have not fetched yet, fetches their avatar. A failed fetch is tried again later.
    fn profile_task(&mut self) -> Task<Msg> {
        let Some(me) = self.presence.user.clone() else { return Task::none() };
        let now = Instant::now();
        if self.profile.as_ref().is_some_and(|p| p.me == me && (p.avatar.is_some() || now < p.retry_at)) {
            return Task::none();
        }
        self.profile = Some(Profile { me: me.clone(), avatar: None, retry_at: now + AVATAR_RETRY });
        let client = self.http.clone();
        let avatar_url = me.avatar.clone();
        Task::perform(cover::fetch_bytes(client, avatar_url), move |avatar| Msg::Profile { me: me.clone(), avatar })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> Link {
        Link::new(reqwest::Client::new()).0
    }

    #[test]
    fn the_one_app_is_the_fixed_id() {
        assert_eq!(APP_ID, "1582017061297848428");
        assert_eq!(link().app_info().id, APP_ID);
    }

    #[test]
    fn a_song_shows_only_when_sharing_and_connected() {
        let mut l = link();
        l.friends = Some("Artist".into());
        assert!(l.showing(true));
        assert!(!l.showing(false));
        l.down = true;
        assert!(!l.showing(true));
    }

    #[test]
    fn an_avatar_for_a_user_we_moved_on_from_is_dropped() {
        let mut l = link();
        let me = |name: &str| Me { name: name.into(), username: name.into(), avatar: String::new(), banner: None, banner_color: None };
        l.profile = Some(Profile { me: me("a"), avatar: None, retry_at: Instant::now() });
        let _ = l.update(Msg::Profile { me: me("b"), avatar: Some(vec![1]) });
        assert!(l.profile.as_ref().unwrap().avatar.is_none());
    }
}
