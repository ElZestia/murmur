//! The Apple Music desktop app.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::now_playing;
#[cfg(windows)]
pub use windows::now_playing;

use crate::sources::Info;

pub const KEY: &str = "apple-music";

pub static INFO: Info = Info {
    key: KEY,
    name: "Apple Music app",
    service: "Apple Music",
    video: false,
    domain: "music.apple.com",
    links: &["https://music.apple.com/"],
    play_label: "Play on Apple Music",
};

/// shortcut: Linux has no desktop player source yet (browser extension still feeds presence); add MPRIS when wanted.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn now_playing() -> Option<crate::sources::Track> {
    None
}
