//! The Browser extension page under Sources: how to install it, and the token it sends.

use crate::Message;
use crate::settings::Settings;
use crate::settings::prefs::Msg as Pref;
use crate::ui::settings::widgets::{back_to_sources, field, note, pill, section};
use crate::ui::theme::{INK, rgb, text_input_style};
use iced::widget::{row, text, text_input};
use iced::{Element, Length};

pub fn page(s: &Settings) -> Vec<Element<'static, Message>> {
    // The token the browser extension sends with each report. Copy it, or make a new one if it leaked or was lost.
    let token_buttons = row![
        pill("Copy", Message::Prefs(Pref::CopyToken)),
        pill("Make new token", Message::Prefs(Pref::NewToken)),
    ]
    .spacing(8);
    let step = |name: &str, help: &str| field(name, text(help.to_string()).size(13).color(rgb(INK)).width(Length::Fill).into());
    let install_sec = section(
        "Install the extension",
        vec![
            note("Works in Chrome, Edge and Brave. You only need to do this once.", false),
            field("1. Download", pill("Download extension", Message::Prefs(Pref::GetExtension))),
            step("2. Unzip", "Unzip it into a folder you will keep. The browser loads the extension from there."),
            step("3. Extensions page", "Open chrome://extensions, edge://extensions or brave://extensions, and turn on Developer mode."),
            step("4. Load it", "Press Load unpacked and choose the unzipped folder."),
            step("5. Connect it", "Copy the token below. On the extension's card, open Details, then Extension options. Paste the token and press Save."),
            step("6. Choose sites", "Crunchyroll, Netflix and Prime Video are off at first. Tick the ones you want in the extension's options."),
        ],
    );
    let token_sec = section(
        "Token",
        vec![
            field("Token", text_input("", &s.browser_token).size(12).style(text_input_style).into()),
            field("", token_buttons.into()),
            note("Paste this into the extension's options page. Making a new token stops the old one. Dota 2 uses the same token, so update its config afterwards.", false),
        ],
    );
    vec![back_to_sources(), install_sec, token_sec]
}
