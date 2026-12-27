//! What the user can choose about the Star Citizen status, as kept in the settings file.

use serde::{Deserialize, Serialize};

/// Star Citizen's settings. Unlike the other sources it starts switched off: the player has to choose to share this.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScSource {
    pub on: bool,
    /// shortcut: plain text, like the browser token; move both to the system's keychain before a public release.
    pub passphrase: String,
    pub options: ScOptions,
}

/// What a line of the Star Citizen status can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScLine {
    Activity,
    Ship,
    Area,  // the planet or moon, never closer
    Place, // the exact place
    Contract,
    Game,
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScOptions {
    pub lines: [ScLine; 2],
    pub clock: bool,
}

impl Default for ScOptions {
    fn default() -> Self {
        ScOptions { lines: [ScLine::Activity, ScLine::Area], clock: true }
    }
}

/// One change to Star Citizen's settings.
#[derive(Debug, Clone, PartialEq)]
pub enum ScEdit {
    Passphrase(String),
    Line(usize, ScLine),
    Clock(bool),
}

impl ScSource {
    pub fn apply(&mut self, edit: ScEdit) {
        match edit {
            ScEdit::Passphrase(v) => self.passphrase = v,
            ScEdit::Line(i, v) => self.options.lines[i] = v,
            ScEdit::Clock(v) => self.options.clock = v,
        }
    }
}
