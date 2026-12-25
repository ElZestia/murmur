//! Games that report a match. Each has a folder with its receiver, setup, status choices, card and Settings page.

pub mod dota;

/// Every game by key and name.
pub const GAMES: &[(&str, &str)] = &[(dota::KEY, dota::NAME)];
