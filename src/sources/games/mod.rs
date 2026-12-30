//! Games Murmur follows. Each has a folder with its connection, status choices, card and Settings page.

pub mod dota;
pub mod star_citizen;

use crate::presence::Card;
use crate::settings::Settings;
use crate::sources::Track;

/// Every game by key and name.
pub const GAMES: &[(&str, &str)] = &[(dota::KEY, dota::NAME), (star_citizen::KEY, star_citizen::NAME)];

/// What a game reports now.
#[derive(Debug, Clone, PartialEq)]
pub enum Game {
    Dota(dota::Match),
    StarCitizen(star_citizen::Session),
}

impl Game {
    /// The game to show now. One being played comes before one in its main menu.
    pub fn live(s: &Settings) -> Option<Game> {
        let games = [dota::live().map(Game::Dota), star_citizen::live().map(Game::StarCitizen)];
        games.into_iter().flatten().filter(|g| g.wanted(s)).min_by_key(Game::is_menu)
    }

    /// Whether the settings let this game show.
    pub fn wanted(&self, s: &Settings) -> bool {
        match self {
            Game::Dota(m) => s.shows(dota::KEY) && (!m.is_menu() || s.dota_options().menu),
            Game::StarCitizen(_) => s.shows(star_citizen::KEY),
        }
    }

    pub fn discord_allowed(&self) -> bool {
        match self {
            Game::Dota(_) => true,
            Game::StarCitizen(_) => star_citizen::DISCORD_ALLOWED,
        }
    }

    pub fn is_menu(&self) -> bool {
        match self {
            Game::Dota(m) => m.is_menu(),
            Game::StarCitizen(session) => session.is_menu(),
        }
    }

    pub fn show(&self, s: &Settings, now: i64) -> (Track, Card) {
        match self {
            Game::Dota(m) => dota::show(m, &s.dota_options(), now),
            Game::StarCitizen(session) => star_citizen::show(session, s, now),
        }
    }

    pub fn track(&self) -> Track {
        match self {
            Game::Dota(m) => m.track(),
            Game::StarCitizen(session) => session.track(),
        }
    }

    pub fn clock_text(&self, now: i64) -> String {
        match self {
            Game::Dota(m) => m.clock_text(now),
            Game::StarCitizen(session) => session.clock_text(now),
        }
    }
}
