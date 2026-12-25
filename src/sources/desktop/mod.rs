//! Players on this computer that Murmur asks directly. Each app has a folder, with one reader per OS it runs on.

pub mod apple_music;

use super::{Info, Track};

pub struct App {
    pub info: &'static Info,
    pub now_playing: fn() -> Option<Track>, // may block; it runs off the UI thread
}

/// In order of priority: the first one with a track wins.
pub static APPS: &[App] = &[App { info: &apple_music::INFO, now_playing: apple_music::now_playing }];
