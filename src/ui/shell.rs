//! The tray icon and the app's windows: opening, focusing, hiding to the tray and closing.

use crate::logs;
use crate::sources::Track;
use crate::ui::tray::{self, Tray};
use iced::widget::{container, text_editor};
use iced::{Element, Length, Padding, Subscription, Task, time, window};
use std::time::Duration;
use tray_icon::menu::MenuEvent;

// tall enough that the full-width cover fits beside a 3-line title and a 3-line detail (see ui_main::cover_side)
const MAIN_SIZE: (f32, f32) = (360.0, 660.0);
const MAIN_MIN: (f32, f32) = (320.0, 420.0); // a small cover, the track, progress and switch need this height
const SETTINGS_SIZE: (f32, f32) = (940.0, 560.0);
const SETTINGS_MIN: (f32, f32) = (940.0, 420.0); // the sidebar, the form and the preview column need this width
const LOGS_SIZE: (f32, f32) = (520.0, 420.0);
/// The strip at the top of each window that macOS draws its buttons over. Backgrounds run under it, content starts below.
/// Other systems keep their own title bar, outside the window's content.
pub const TITLEBAR: f32 = if cfg!(target_os = "macos") { 28.0 } else { 0.0 };

#[derive(Debug, Clone)]
pub enum Msg {
    TrayPoll,
    CloseRequested(window::Id),
    OpenSettings,
    LogsAction(text_editor::Action),
}

/// What a tray click asks of the rest of the app; the windows are handled here.
pub enum Act {
    Quit,
    Share(bool),
    About, // the tray's update line was clicked
}

enum TrayAct {
    Quit,
    Show,
    Settings,
    Logs,
    Share(bool),
    Update,
}

/// Which window an id belongs to.
pub enum Win {
    Main,
    Settings,
    Logs,
}

pub struct Shell {
    tray: Option<Tray>,
    now_text: String,
    update_text: Option<String>,
    main: Option<window::Id>,
    settings: Option<window::Id>,
    logs: Option<window::Id>,
    pub log_text: text_editor::Content, // the Logs window's text, kept in step with the log
}

/// The title bar icon. Made small here, since Windows shrinks a large one roughly.
fn window_icon() -> Option<window::Icon> {
    // macOS windows have no icon, and making one takes half a second in a debug build
    if cfg!(target_os = "macos") {
        return None;
    }
    let side = if cfg!(windows) { 32 } else { 128 };
    let img = image::load_from_memory(include_bytes!("../../packaging/icon.png")).ok()?;
    let small = img.resize_exact(side, side, image::imageops::FilterType::Lanczos3).into_rgba8();
    window::icon::from_rgba(small.into_raw(), side, side).ok()
}

fn window_settings(size: (f32, f32), min: Option<(f32, f32)>) -> window::Settings {
    window::Settings {
        size: iced::Size::new(size.0, size.1 + TITLEBAR),
        resizable: true,
        min_size: min.map(|m| iced::Size::new(m.0, m.1 + TITLEBAR)),
        exit_on_close_request: false,
        icon: window_icon(),
        #[cfg(target_os = "macos")]
        platform_specific: window::settings::PlatformSpecific { title_hidden: true, titlebar_transparent: true, fullsize_content_view: true },
        ..Default::default()
    }
}

/// The Logs window: the log as text you can select and copy. Edits are ignored, so it stays read-only.
pub fn logs_view(content: &text_editor::Content) -> Element<'_, Msg> {
    let log = text_editor(content).on_action(Msg::LogsAction).size(12).padding(12).height(Length::Fill);
    container(log).padding(Padding::default().top(TITLEBAR)).into()
}

impl Shell {
    /// Builds the tray and opens the main window.
    pub fn new() -> (Shell, Task<Msg>) {
        let tray = match Tray::build() {
            Ok(t) => Some(t),
            Err(e) => {
                logs::push(&format!("Tray unavailable: {e}"));
                None
            }
        };
        let (main, open) = window::open(window_settings(MAIN_SIZE, Some(MAIN_MIN)));
        (Shell { tray, now_text: String::new(), update_text: None, main: Some(main), settings: None, logs: None, log_text: text_editor::Content::new() }, open.discard())
    }

    pub fn subscription() -> Subscription<Msg> {
        Subscription::batch([time::every(Duration::from_millis(200)).map(|_| Msg::TrayPoll), window::close_requests().map(Msg::CloseRequested)])
    }

    /// The Settings window, so a system window can open on top of it.
    pub fn settings_id(&self) -> Option<window::Id> {
        self.settings
    }

    pub fn which(&self, id: window::Id) -> Win {
        if Some(id) == self.settings {
            Win::Settings
        } else if Some(id) == self.logs {
            Win::Logs
        } else {
            Win::Main
        }
    }

    pub fn update(&mut self, msg: Msg) -> (Task<Msg>, Vec<Act>) {
        match msg {
            Msg::TrayPoll => {
                self.refresh_logs();
                self.on_tray()
            }
            Msg::CloseRequested(id) => (self.on_close(id), Vec::new()),
            // the same window the tray opens: opens it, or brings the open one to the front
            Msg::OpenSettings => (self.open_window(|s| &mut s.settings, SETTINGS_SIZE, Some(SETTINGS_MIN)), Vec::new()),
            // selecting and copying work; typing or pasting does not change the log
            Msg::LogsAction(a) => {
                if !a.is_edit() {
                    self.log_text.perform(a);
                }
                (Task::none(), Vec::new())
            }
        }
    }

    /// Keeps the Logs text in step with the log, but waits while the user has part of it selected.
    fn refresh_logs(&mut self) {
        if self.logs.is_none() || self.log_text.selection().is_some() {
            return;
        }
        let text = logs::snapshot().join("\n");
        if text != self.log_text.text() {
            self.log_text = text_editor::Content::with_text(&text);
        }
    }

    /// Mirrors the sharing switch on the tray's check item.
    pub fn set_sharing(&self, on: bool) {
        if let Some(t) = &self.tray {
            t.set_sharing(on);
        }
    }

    /// Keeps the tray's track line and icon in step with what is playing.
    pub fn sync_tray(&mut self, live: Option<Track>, sharing: bool, showing: bool, update: Option<&str>) {
        let now = live.map_or("Nothing playing".to_string(), |t| format!("{} — {}", t.title, t.artist));
        let look = tray::look_for(sharing, showing);
        let Some(tray) = self.tray.as_mut() else { return };
        if now != self.now_text {
            tray.set_now(&now);
            self.now_text = now;
        }
        if let Err(e) = tray.set_look(look) {
            logs::push(&format!("Tray icon not updated: {e}"));
        }
        if update != self.update_text.as_deref() {
            match tray.set_update(update) {
                Ok(()) => self.update_text = update.map(String::from),
                Err(e) => {
                    logs::push(&format!("Tray update line not changed: {e}"));
                    self.update_text = update.map(String::from); // not retried on every message
                }
            }
        }
    }

    fn on_tray(&mut self) -> (Task<Msg>, Vec<Act>) {
        let acts: Vec<TrayAct> = {
            let Some(tray) = &self.tray else { return (Task::none(), Vec::new()) };
            std::iter::from_fn(|| MenuEvent::receiver().try_recv().ok())
                .filter_map(|e| {
                    if e.id == *tray.quit.id() {
                        Some(TrayAct::Quit)
                    } else if e.id == *tray.show.id() {
                        Some(TrayAct::Show)
                    } else if e.id == *tray.settings.id() {
                        Some(TrayAct::Settings)
                    } else if e.id == *tray.logs.id() {
                        Some(TrayAct::Logs)
                    } else if e.id == *tray.update.id() {
                        Some(TrayAct::Update)
                    } else if e.id == *tray.share.id() {
                        Some(TrayAct::Share(tray.share.is_checked())) // native check items flip themselves
                    } else {
                        None
                    }
                })
                .collect()
        };
        let (mut tasks, mut out) = (Vec::new(), Vec::new());
        for act in acts {
            match act {
                TrayAct::Quit => out.push(Act::Quit),
                TrayAct::Show => {
                    tasks.push(self.open_window(|s| &mut s.main, MAIN_SIZE, Some(MAIN_MIN)));
                }
                TrayAct::Settings => tasks.push(self.open_window(|s| &mut s.settings, SETTINGS_SIZE, Some(SETTINGS_MIN))),
                TrayAct::Logs => tasks.push(self.open_window(|s| &mut s.logs, LOGS_SIZE, None)),
                TrayAct::Share(on) => out.push(Act::Share(on)),
                TrayAct::Update => out.push(Act::About),
            }
        }
        (Task::batch(tasks), out)
    }

    /// Opens a window once, or brings the open one to the front. A new window is focused as soon as it opens.
    fn open_window(&mut self, slot: fn(&mut Shell) -> &mut Option<window::Id>, size: (f32, f32), min: Option<(f32, f32)>) -> Task<Msg> {
        if let Some(id) = *slot(self) {
            return window::gain_focus(id);
        }
        let (id, open) = window::open(window_settings(size, min));
        *slot(self) = Some(id);
        open.then(window::gain_focus)
    }

    fn on_close(&mut self, id: window::Id) -> Task<Msg> {
        if Some(id) == self.main {
            // without a tray there is no way back to a hidden window, so really quit
            if self.tray.is_none() {
                return iced::exit();
            }
            // really close it (not hide) so its drawing memory is freed; "Open window" makes a new one
            self.main = None;
            return window::close(id);
        }
        if Some(id) == self.settings {
            self.settings = None;
        }
        if Some(id) == self.logs {
            self.logs = None;
        }
        window::close(id)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_carry_the_icon_where_the_system_shows_it() {
        assert_eq!(super::window_icon().is_some(), !cfg!(target_os = "macos"));
    }
}
