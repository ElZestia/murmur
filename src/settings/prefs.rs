//! The settings the user edits: the values, their file, the browser token and the saved custom statuses.

use crate::discord::link::APP_ID;
use crate::presence::manual::{self, Draft, Field, ManualPreset};
use crate::settings::{self, Edit, Settings};
use crate::logs;
use crate::sources::browser;
use crate::sources::games::dota;
use iced::Task;
use std::path::PathBuf;

/// The extension's zip in the newest release.
const EXTENSION_URL: &str = "https://github.com/ElZestia/murmur/releases/latest/download/murmur-browser-extension.zip";

#[derive(Debug, Clone)]
pub enum Msg {
    Edit(Edit),
    CopyToken,
    NewToken,
    GetExtension,
    Manual(ManualMsg),
}

/// Everything the custom status page can do.
#[derive(Debug, Clone)]
pub enum ManualMsg {
    NewStatus,
    EditStatus(String),
    Field(Field),
    Save { show: bool },
    CloseEditor,
    Show(String),
    Stop,
    Copy(String),
    Delete(String),
}

pub struct Prefs {
    pub settings: Settings,
    pub draft: Option<Draft>, // the status open in the editor
    path: Option<PathBuf>,
}

impl Prefs {
    /// Loads the settings file and makes the browser token on first launch.
    pub fn load() -> Prefs {
        let path = settings::default_path();
        let mut settings = path.as_deref().map(settings::load).unwrap_or_default();
        settings.manual.restart_clock(manual::now_ms());
        let first_launch = settings.browser_token.is_empty();
        if first_launch {
            settings.browser_token = browser::new_token();
        }
        let prefs = Prefs { settings, draft: None, path };
        if first_launch {
            prefs.save();
        }
        prefs
    }

    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Edit(edit) => {
                settings::apply(&mut self.settings, edit);
                self.save();
                Task::none()
            }
            Msg::CopyToken => iced::clipboard::write(self.settings.browser_token.clone()),
            Msg::NewToken => {
                // the old token stops working at once; the extension needs the new one pasted in
                self.settings.browser_token = browser::new_token();
                browser::set_token(self.settings.browser_token.clone());
                dota::set_token(self.settings.browser_token.clone());
                self.save();
                logs::push("Made a new browser token. Paste the new one from Settings into the extension.");
                Task::none()
            }
            Msg::GetExtension => {
                if let Err(e) = open::that_detached(EXTENSION_URL) {
                    logs::push(&format!("Could not open the browser: {e}. Download the extension from {EXTENSION_URL}"));
                }
                Task::none()
            }
            Msg::Manual(m) => self.manual(m),
        }
    }

    fn manual(&mut self, msg: ManualMsg) -> Task<Msg> {
        let now = manual::now_ms();
        match msg {
            ManualMsg::NewStatus => {
                let preset = ManualPreset { app_id: APP_ID.into(), ..Default::default() };
                self.draft = Some(Draft { original: None, preset, error: None });
            }
            ManualMsg::EditStatus(name) => {
                if let Some(p) = self.settings.manual.find(&name) {
                    self.draft = Some(Draft { original: Some(name.clone()), preset: p.clone(), error: None });
                }
            }
            ManualMsg::Field(field) => {
                if let Some(d) = self.draft.as_mut() {
                    d.preset.set(field);
                    d.error = None;
                }
            }
            ManualMsg::CloseEditor => self.draft = None,
            ManualMsg::Save { show } => {
                if let Some(d) = self.draft.clone() {
                    let result = d.preset.validated().and_then(|clean| {
                        let name = clean.name.clone();
                        self.settings.manual.save(clean, d.original.as_deref()).map(|()| name)
                    });
                    match result {
                        Ok(name) => {
                            if show {
                                self.settings.manual.show(&name, now);
                            }
                            self.draft = None;
                            self.save();
                        }
                        Err(e) => {
                            if let Some(d) = self.draft.as_mut() {
                                d.error = Some(e);
                            }
                        }
                    }
                }
            }
            ManualMsg::Show(name) => {
                if self.settings.manual.find(&name).is_some() {
                    self.settings.manual.show(&name, now);
                    self.save();
                }
            }
            ManualMsg::Stop => {
                self.settings.manual.stop();
                self.save();
            }
            ManualMsg::Copy(name) => {
                return match self.settings.manual.find(&name) {
                    Some(p) => iced::clipboard::write(manual::export(p)),
                    None => Task::none(),
                };
            }
            ManualMsg::Delete(name) => {
                self.settings.manual.delete(&name);
                if self.draft.as_ref().and_then(|d| d.original.as_deref()) == Some(name.as_str()) {
                    self.draft = None;
                }
                self.save();
            }
        }
        Task::none()
    }

    fn save(&self) {
        if let Some(path) = &self.path
            && let Err(e) = settings::save(path, &self.settings)
        {
            logs::push(&format!("Could not save settings: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No file path, so a test never writes the real settings.
    fn prefs() -> Prefs {
        Prefs { settings: Settings::default(), draft: None, path: None }
    }

    #[test]
    fn an_edit_reaches_the_settings() {
        let mut p = prefs();
        let _ = p.update(Msg::Edit(Edit::Progress(false)));
        assert!(!p.settings.progress_bar);
    }

    #[test]
    fn a_new_status_opens_in_the_editor_with_the_built_in_app() {
        let mut p = prefs();
        let _ = p.update(Msg::Manual(ManualMsg::NewStatus));
        let d = p.draft.expect("the editor is open");
        assert_eq!(d.preset.app_id, APP_ID);
        assert_eq!(d.original, None);
    }
}
