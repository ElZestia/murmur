//! The app itself: it owns each part, routes messages between them and draws the windows.

use crate::discord::link::{self, Link};
use crate::media::player::{self, Player};
use crate::presence::{self, manual};
use crate::logs;
use crate::settings::Edit;
use crate::settings::update::{self, Updates};
use crate::settings::prefs::{self, ManualMsg, Prefs};
use crate::sources::games::dota;
use crate::sources::{Track, browser};
use crate::ui::shell::{self, Shell, Win};
use crate::ui::{self, main_window};
use iced::{Element, Subscription, Task, time, window};

/// Each part of the app has its own message; the root only routes them.
#[derive(Debug, Clone)]
pub enum Message {
    Player(player::Msg),
    Link(link::Msg),
    Prefs(prefs::Msg),
    Shell(shell::Msg),
    Sharing(bool),
    Tab(ui::settings::Tab),
    SourceSearch(String),
    Dota(dota::Msg),
    Update(update::Msg),
}

pub struct App {
    prefs: Prefs,
    player: Player,
    link: Link,
    shell: Shell,
    sharing: bool,
    tab: ui::settings::Tab,
    search: String, // the Sources search box
    dota: dota::Setup,
    http: reqwest::Client,
    updates: Updates,
}

/// Shown in the Settings preview when nothing is playing.
fn sample() -> Track {
    Track { title: "Getting Older".into(), artist: "Billie Eilish".into(), album: "Happier Than Ever".into(), duration: 244.0, position: 134.0, ..Default::default() }
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let http = reqwest::Client::new();
        let prefs = Prefs::load();
        browser::set_token(prefs.settings.browser_token.clone());
        browser::start();
        dota::start(prefs.settings.browser_token.clone());
        let (shell, open) = Shell::new();
        let (link, check) = Link::new(http.clone());
        let dota = dota::Setup::check(&prefs.settings.sources.dota2.dir, &prefs.settings.browser_token);
        let app = App { dota, prefs, player: Player::new(http.clone()), link, shell, sharing: true, tab: Default::default(), search: String::new(), http, updates: Updates::default() };
        let mut tasks = vec![open.map(Message::Shell), Task::done(Message::Player(player::Msg::Tick)), check.map(Message::Link)];
        if app.prefs.settings.check_updates {
            tasks.push(Task::done(Message::Update(update::Msg::Tick))); // the startup check
        }
        (app, Task::batch(tasks))
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        let task = match msg {
            Message::Player(m) => self.player.update(m, &self.prefs.settings).map(Message::Player),
            Message::Link(m) => self.link.update(m).map(Message::Link),
            Message::Prefs(m) => self.on_prefs(m),
            Message::Shell(m) => {
                let (task, acts) = self.shell.update(m);
                let mut tasks = vec![task.map(Message::Shell)];
                for act in acts {
                    match act {
                        shell::Act::Quit => {
                            self.link.quit();
                            return iced::exit();
                        }
                        shell::Act::Share(on) => tasks.push(Task::done(Message::Sharing(on))),
                        shell::Act::About => tasks.push(Task::done(Message::Update(update::Msg::ShowAbout))),
                    }
                }
                Task::batch(tasks)
            }
            Message::SourceSearch(q) => {
                self.search = q;
                Task::none()
            }
            Message::Dota(m) => self.on_dota(m),
            Message::Update(m) => self.on_update(m),
            Message::Tab(t) => {
                self.tab = t;
                if matches!(t, ui::settings::Tab::Sources | ui::settings::Tab::Dota) {
                    self.check_dota(); // the game may have moved, or the config been deleted, since the last look
                }
                // the editor is a menu page: opening it starts a blank status when none is open
                if t == ui::settings::Tab::Editor && self.prefs.draft.is_none() {
                    self.prefs.update(prefs::Msg::Manual(ManualMsg::NewStatus)).map(Message::Prefs)
                } else {
                    Task::none()
                }
            }
            Message::Sharing(on) => {
                self.sharing = on;
                self.shell.set_sharing(on);
                Task::none()
            }
        };
        let game = self.live_match();
        let hero = self.player.sync_hero(game.as_ref().map(|m| m.hero.as_str())).map(Message::Player);
        let profile = self.link.sync(&self.player, &self.prefs.settings, self.sharing).map(Message::Link);
        self.shell.sync_tray(game.map(|m| m.track()).or_else(|| self.player.live_track()), self.sharing, self.link.showing(self.sharing), self.updates.available().map(|l| l.tag.as_str()));
        Task::batch([task, hero, profile])
    }

    /// The Dota 2 match on now, unless matches are switched off. It comes before music, and the main menu after, as on Discord.
    fn live_match(&self) -> Option<dota::Match> {
        let s = &self.prefs.settings;
        dota::live().filter(|m| s.shows(dota::KEY) && (!m.is_menu() || (s.dota_options().menu && self.player.live_track().is_none())))
    }

    /// Starts a check unless one is running. `manual` is a click on the button, so its failure is shown.
    fn start_check(&mut self, manual: bool) -> Task<Message> {
        if !self.updates.begin() {
            return Task::none();
        }
        Task::perform(update::fetch(self.http.clone()), move |r| Message::Update(update::Msg::Done(manual, r)))
    }

    fn on_update(&mut self, msg: update::Msg) -> Task<Message> {
        match msg {
            // a tick that arrives after the switch went off is dropped
            update::Msg::Tick if self.prefs.settings.check_updates => self.start_check(false),
            update::Msg::Tick => Task::none(),
            update::Msg::Check => self.start_check(true),
            update::Msg::Done(manual, result) => {
                if let Err(e) = &result {
                    logs::push(&format!("Update check failed: {e}"));
                }
                self.updates.finish(manual, result, chrono::Local::now());
                Task::none()
            }
            update::Msg::OpenRelease => {
                // only the release this build is older than, and only its fixed page
                if let Some(latest) = self.updates.available() {
                    let page = latest.page();
                    if let Err(e) = open::that_detached(&page) {
                        logs::push(&format!("Could not open the browser: {e}. The release is at {page}"));
                    }
                }
                Task::none()
            }
            update::Msg::ShowAbout => {
                self.tab = ui::settings::Tab::About;
                Task::done(Message::Shell(shell::Msg::OpenSettings))
            }
        }
    }

    fn check_dota(&mut self) {
        self.dota = dota::Setup::check(&self.prefs.settings.sources.dota2.dir, &self.prefs.settings.browser_token);
    }

    fn on_dota(&mut self, msg: dota::Msg) -> Task<Message> {
        match msg {
            dota::Msg::Browse => {
                let Some(id) = self.shell.settings_id() else { return Task::none() };
                let start = [Some(self.prefs.settings.sources.dota2.dir.clone().into()), self.dota.found.clone()].into_iter().flatten().find(|p: &std::path::PathBuf| p.is_dir());
                // opened from the window's own thread, which macOS requires, and kept on top of Settings
                window::run(id, move |w| {
                    let mut dialog = rfd::AsyncFileDialog::new().set_title("Choose the Dota 2 folder").set_parent(&w);
                    if let Some(dir) = start {
                        dialog = dialog.set_directory(dir);
                    }
                    dialog.pick_folder()
                })
                .then(|picked| Task::perform(picked, |f| Message::Dota(dota::Msg::Picked(f.map(|f| f.path().to_path_buf())))))
            }
            dota::Msg::Picked(None) => Task::none(),
            dota::Msg::Picked(Some(picked)) => match dota::game_root(&picked) {
                Some(root) => {
                    let task = self.on_prefs(prefs::Msg::Edit(Edit::DotaDir(root.display().to_string())));
                    self.check_dota();
                    task
                }
                // the folder in use stays as it was
                None => {
                    self.dota.bad_pick = Some(picked);
                    Task::none()
                }
            },
            dota::Msg::WriteConfig => {
                self.dota.cfg = dota::write_cfg(&self.prefs.settings.sources.dota2.dir, &self.prefs.settings.browser_token);
                Task::none()
            }
        }
    }

    fn on_prefs(&mut self, msg: prefs::Msg) -> Task<Message> {
        let store_changed = matches!(msg, prefs::Msg::Edit(Edit::Store(_)));
        let turned_on = matches!(msg, prefs::Msg::Edit(Edit::CheckUpdates(true)));
        let opens = matches!(msg, prefs::Msg::Manual(ManualMsg::NewStatus | ManualMsg::EditStatus(_)));
        let task = self.prefs.update(msg).map(Message::Prefs);
        // the status editor is its own page: opening a status goes there, and saving or cancelling comes back
        if opens && self.prefs.draft.is_some() {
            self.tab = ui::settings::Tab::Editor;
        } else if self.tab == ui::settings::Tab::Editor && self.prefs.draft.is_none() {
            self.tab = ui::settings::Tab::Custom;
        }
        let mut tasks = vec![task];
        if store_changed {
            // covers and links came from the old store
            tasks.push(self.player.store_changed(&self.prefs.settings).map(Message::Player));
        }
        // switching on looks at once when nothing is known yet, rather than waiting a day
        if turned_on && self.updates.latest.is_none() {
            tasks.push(self.start_check(false));
        }
        Task::batch(tasks)
    }

    fn settings_ctx(&self) -> ui::settings::Ctx {
        let s = &self.prefs.settings;
        let now = manual::now_ms();
        let shown = presence::manual_show(s, self.player.live_track().is_some(), now, &self.link.app_info()).map(|(_, card)| card);
        // a source's page previews what plays there now, or the sample
        let here = |t: &Track| !matches!(self.tab, ui::settings::Tab::Source(key) if key != t.source);
        let track = self.player.live_track().filter(here).unwrap_or_else(sample);
        let game = dota::live().filter(|m| !m.is_menu()); // the sample shows more than the menu would
        let art = match self.tab {
            ui::settings::Tab::Dota => self.player.hero_art().filter(|_| game.is_some()),
            _ => self.player.art_for(&track),
        };
        ui::settings::Ctx {
            settings: s.clone(),
            tab: self.tab,
            search: self.search.clone(),
            manual: shown,
            showing: s.manual.describe(),
            draft: self.prefs.draft.clone(),
            dota: self.dota.clone(),
            updates: self.updates.clone(),
            reports: dota::reports(),
            game: game.unwrap_or_else(|| dota::Match::sample(now)),
            app: self.link.app_info(),
            lookup: self.player.shown_lookup(&track, s),
            cover: art.map(|a| a.handle.clone()),
            region: self.player.region().map(String::from),
            who: ui::settings::Who {
                me: self.link.profile.as_ref().map(|p| p.me.clone()),
                avatar: self.link.profile.as_ref().and_then(|p| p.avatar.clone()),
            },
            backdrop: art.map(|a| (a.backdrop.clone(), a.scrim)),
            track,
        }
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Message> {
        match self.shell.which(id) {
            Win::Settings => ui::settings::view(self.settings_ctx()),
            Win::Logs => shell::logs_view(&self.shell.log_text).map(Message::Shell),
            Win::Main => {
                let game = self.live_match();
                let match_clock = game.as_ref().map(|m| m.clock_text(manual::now_ms()));
                let (track, art) = match game {
                    Some(m) => (Some(m.track()), self.player.hero_art()),
                    None => {
                        let track = self.player.live_track();
                        let art = track.as_ref().and_then(|t| self.player.art_for(t));
                        (track, art)
                    }
                };
                let cover = art.map(|a| a.handle.clone());
                let status = main_window::status(self.sharing, track.as_ref(), self.link.down, self.link.friends.as_deref());
                main_window::view(main_window::MainView { track, match_clock, cover, backdrop: self.player.backdrop(), sharing: self.sharing, status, update: self.updates.available().map(|l| l.tag.clone()) })
            }
        }
    }

    pub fn title(&self, id: window::Id) -> String {
        match self.shell.which(id) {
            Win::Settings => "Settings".into(),
            Win::Logs => "Logs".into(),
            Win::Main => "Murmur".into(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let daily = if self.prefs.settings.check_updates { time::every(update::EVERY).map(|_| Message::Update(update::Msg::Tick)) } else { Subscription::none() };
        Subscription::batch([self.player.subscription().map(Message::Player), Shell::subscription().map(Message::Shell), daily])
    }
}
