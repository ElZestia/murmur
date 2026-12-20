// Release builds on Windows are GUI apps: no console window at launch.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod browser;
mod color;
mod cover;
mod discord;
mod dota;
mod link;
mod logs;
mod manual;
mod player;
mod prefs;
mod presence;
mod settings;
mod shell;
mod source;
mod style;
mod tray;
mod ui_main;
mod ui_settings;

use iced::{Element, Subscription, Task, window};
use link::Link;
use player::Player;
use prefs::{ManualMsg, Prefs};
use settings::Edit;
use shell::{Shell, Win};
use source::Track;

/// Each part of the app has its own message; the root only routes them.
#[derive(Debug, Clone)]
pub enum Message {
    Player(player::Msg),
    Link(link::Msg),
    Prefs(prefs::Msg),
    Shell(shell::Msg),
    Sharing(bool),
    Tab(ui_settings::Tab),
    SourceSearch(String),
}

struct App {
    prefs: Prefs,
    player: Player,
    link: Link,
    shell: Shell,
    sharing: bool,
    tab: ui_settings::Tab,
    search: String, // the Sources search box
}

/// Shown in the Settings preview when nothing is playing.
fn sample() -> Track {
    Track { title: "Getting Older".into(), artist: "Billie Eilish".into(), album: "Happier Than Ever".into(), duration: 244.0, position: 134.0, paused: false }
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        let http = reqwest::Client::new();
        let prefs = Prefs::load();
        browser::set_token(prefs.settings.browser_token.clone());
        browser::start();
        dota::start(prefs.settings.browser_token.clone());
        let (shell, open) = Shell::new();
        let (link, check) = Link::new(http.clone());
        let app = App { prefs, player: Player::new(http), link, shell, sharing: true, tab: Default::default(), search: String::new() };
        let tasks = [open.map(Message::Shell), Task::done(Message::Player(player::Msg::Tick)), check.map(Message::Link)];
        (app, Task::batch(tasks))
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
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
                    }
                }
                Task::batch(tasks)
            }
            Message::SourceSearch(q) => {
                self.search = q;
                Task::none()
            }
            Message::Tab(t) => {
                self.tab = t;
                // the editor is a menu page: opening it starts a blank status when none is open
                if t == ui_settings::Tab::Editor && self.prefs.draft.is_none() {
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
        let profile = self.link.sync(&self.player, &self.prefs.settings, self.sharing).map(Message::Link);
        self.shell.sync_tray(self.player.live_track(), self.sharing, self.link.showing(self.sharing));
        Task::batch([task, profile])
    }

    fn on_prefs(&mut self, msg: prefs::Msg) -> Task<Message> {
        let store_changed = matches!(msg, prefs::Msg::Edit(Edit::Store(_)));
        let opens = matches!(msg, prefs::Msg::Manual(ManualMsg::NewStatus | ManualMsg::EditStatus(_)));
        let task = self.prefs.update(msg).map(Message::Prefs);
        // the status editor is its own page: opening a status goes there, and saving or cancelling comes back
        if opens && self.prefs.draft.is_some() {
            self.tab = ui_settings::Tab::Editor;
        } else if self.tab == ui_settings::Tab::Editor && self.prefs.draft.is_none() {
            self.tab = ui_settings::Tab::Custom;
        }
        if store_changed {
            // covers and links came from the old store
            Task::batch([task, self.player.store_changed(&self.prefs.settings).map(Message::Player)])
        } else {
            task
        }
    }

    fn settings_ctx(&self) -> ui_settings::Ctx {
        let s = &self.prefs.settings;
        let now = manual::now_ms();
        let shown = presence::manual_show(s, self.player.live_track().is_some(), now, &self.link.app_info()).map(|(_, card)| card);
        let track = self.player.live_track().unwrap_or_else(sample);
        let art = self.player.art_for(&track);
        ui_settings::Ctx {
            settings: s.clone(),
            tab: self.tab,
            search: self.search.clone(),
            manual: shown,
            showing: s.manual.describe(),
            draft: self.prefs.draft.clone(),
            app: self.link.app_info(),
            lookup: self.player.shown_lookup(&track, s),
            cover: art.map(|a| a.handle.clone()),
            region: self.player.region().map(String::from),
            who: ui_settings::Who {
                me: self.link.profile.as_ref().map(|p| p.me.clone()),
                avatar: self.link.profile.as_ref().and_then(|p| p.avatar.clone()),
            },
            backdrop: art.map(|a| (a.backdrop.clone(), a.scrim)),
            track,
        }
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        match self.shell.which(id) {
            Win::Settings => ui_settings::view(self.settings_ctx()),
            Win::Logs => shell::logs_view(&self.shell.log_text).map(Message::Shell),
            Win::Main => {
                let track = self.player.live_track();
                let cover = track.as_ref().and_then(|t| self.player.art_for(t)).map(|a| a.handle.clone());
                let status = ui_main::status(self.sharing, track.as_ref(), self.link.down, self.link.friends.as_deref());
                ui_main::view(ui_main::MainView { track, cover, backdrop: self.player.backdrop(), sharing: self.sharing, status })
            }
        }
    }

    fn title(&self, id: window::Id) -> String {
        match self.shell.which(id) {
            Win::Settings => "Settings".into(),
            Win::Logs => "Logs".into(),
            Win::Main => "Murmur".into(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([self.player.subscription().map(Message::Player), Shell::subscription().map(Message::Shell)])
    }
}

fn main() -> iced::Result {
    iced::daemon(App::boot, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .font(ui_main::FONT_REGULAR)
        .font(ui_main::FONT_SEMIBOLD)
        .default_font(iced::Font::with_name(ui_main::FAMILY))
        .run()
}
