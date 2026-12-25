// Release builds on Windows are GUI apps: no console window at launch.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod discord;
mod logs;
mod media;
mod presence;
mod settings;
mod sources;
mod ui;

use app::{App, Message};
use ui::theme;

fn main() -> iced::Result {
    iced::daemon(App::boot, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .font(theme::FONT_REGULAR)
        .font(theme::FONT_SEMIBOLD)
        .default_font(iced::Font::with_name(theme::FAMILY))
        .run()
}
