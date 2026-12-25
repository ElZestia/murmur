//! What the user can choose about the Dota 2 status, as kept in the settings file.

use crate::settings::{Detail, Line, Listen, Settings};
use serde::{Deserialize, Serialize};

/// Dota 2's settings: the folder it is set up in, and its status, whose choices fit a match rather than a track.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DotaSource {
    #[serde(alias = "own")] // shortcut: as in `settings::Source`
    pub override_global: bool,
    pub dir: String, // the "dota 2 beta" folder the user chose; empty until then
    #[serde(alias = "look")] // shortcut: as in `settings::Source`
    pub options: DotaOptions,
}

/// What a line of the Dota 2 status can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DotaLine {
    Hero,
    HeroScore,
    LevelScore,
    Level,
    Score,
    TeamScore,
    LastHits,
    Gpm,
    LastHitsGpm,
    Team,
    Game,
    Nothing,
}

/// The Dota 2 status, in a match's own terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DotaOptions {
    pub detail: Detail,
    pub lines: [DotaLine; 2],
    pub listen: Listen,
    pub clock: bool,
    pub picture: bool,
    pub dead: bool, // says so while the hero is dead
    pub menu: bool, // shows in the main menu too, while nothing else does
    pub button_text: String,
    pub button_url: String,
}

impl Default for DotaOptions {
    fn default() -> Self {
        DotaOptions {
            detail: Detail::Full,
            lines: [DotaLine::Hero, DotaLine::LevelScore],
            listen: Listen::First,
            clock: true,
            picture: true,
            dead: true,
            menu: true,
            button_text: String::new(),
            button_url: String::new(),
        }
    }
}

impl DotaOptions {
    /// The global options for a match: the hero stands in for the title, level and score for the artist,
    /// and the team for the album. Settings only a track has, such as the progress bar, do not apply.
    pub fn following(s: &Settings) -> DotaOptions {
        let line = |l: Line| match l {
            Line::Title => DotaLine::Hero,
            Line::Artist | Line::ArtistAlbum => DotaLine::LevelScore,
            Line::Album => DotaLine::Team,
            Line::TitleArtist => DotaLine::HeroScore,
            Line::Service => DotaLine::Game,
            Line::Nothing => DotaLine::Nothing,
        };
        DotaOptions {
            detail: s.detail,
            lines: [line(s.lines[0]), line(s.lines[1])],
            listen: s.listen,
            clock: true,
            picture: true,
            dead: true,
            menu: true,
            button_text: s.button_text.clone(),
            button_url: s.button_url.clone(),
        }
    }

    pub fn apply(&mut self, edit: DotaEdit) {
        match edit {
            DotaEdit::Detail(v) => self.detail = v,
            DotaEdit::Line(i, v) => self.lines[i] = v,
            DotaEdit::Listen(v) => self.listen = v,
            DotaEdit::Clock(v) => self.clock = v,
            DotaEdit::Picture(v) => self.picture = v,
            DotaEdit::Dead(v) => self.dead = v,
            DotaEdit::Menu(v) => self.menu = v,
            DotaEdit::ButtonText(v) => self.button_text = v,
            DotaEdit::ButtonUrl(v) => self.button_url = v,
        }
    }
}

/// One change to the Dota 2 status.
#[derive(Debug, Clone, PartialEq)]
pub enum DotaEdit {
    Detail(Detail),
    Line(usize, DotaLine),
    Listen(Listen),
    Clock(bool),
    Picture(bool),
    Dead(bool),
    Menu(bool),
    ButtonText(String),
    ButtonUrl(String),
}
