//! The Star Citizen page under Sources: switch it on, paste the game's passphrase, then choose what the status says.

use super::{Connection, DISCORD_ALLOWED, KEY, NAME, ScEdit, ScLine};
use crate::Message;
use crate::settings::prefs::Msg as Pref;
use crate::settings::{Detail, Edit, Settings};
use crate::ui::settings::widgets::{Choice, back_to_sources, check, field, note, pick, section, source_row};
use crate::ui::theme::{ACCENT, INK, OFF, RED, rgb, text_input_style};
use iced::widget::{text, text_input};
use iced::{Element, Length};

/// One line of state for the Sources list, and its colour.
pub fn summary(s: &Settings, connection: Connection) -> (&'static str, [u8; 3]) {
    match connection {
        _ if !s.shows(KEY) => ("", OFF),
        _ if s.star_citizen.passphrase.trim().is_empty() => ("Needs setup", ACCENT),
        Connection::Refused => ("Passphrase refused", RED),
        Connection::Connected => ("Connected", OFF),
        Connection::Off | Connection::Waiting => ("Waiting for the game", OFF),
    }
}

fn line_label(line: ScLine) -> &'static str {
    match line {
        ScLine::Activity => "What I am doing",
        ScLine::Ship => "Ship",
        ScLine::Area => "Planet or moon",
        ScLine::Place => "Exact place",
        ScLine::Contract => "Tracked contract",
        ScLine::Game => "Name of the game",
        ScLine::Nothing => "Nothing",
    }
}

pub fn page(s: &Settings, connection: Connection) -> Vec<Element<'static, Message>> {
    let source = &s.star_citizen;
    let mut about = vec![source_row("Follow Star Citizen", s.shows(KEY), |v| Edit::Show(KEY, v))];
    if DISCORD_ALLOWED {
        about.push(note("It takes priority over music and custom statuses.", false));
    } else {
        about.push(note("Shown only in Murmur for now. Nothing from the game goes to Discord until RSI permits it.", false));
    }

    let passphrase = text_input("Paste it from the game", &source.passphrase)
        .secure(true)
        .on_input(|v| Message::Prefs(Pref::Edit(Edit::StarCitizen(ScEdit::Passphrase(v)))))
        .width(Length::Fixed(270.0))
        .size(14.0)
        .style(text_input_style);
    let (state, color) = match summary(s, connection) {
        ("", _) => ("Switched off above", OFF),
        ("Needs setup", _) => ("Waiting for the passphrase", OFF),
        ("Connected", _) => ("Connected", INK),
        other => other,
    };
    let mut setup = vec![
        note("In the game, open Options, then Comms, FOIP, VR & Head Tracking. Set Game Telemetry to Yes and copy the Game Telemetry Passphrase.", false),
        field("Passphrase", passphrase.into()),
        field("Connection", text(state).size(14).color(rgb(color)).into()),
    ];
    if connection == Connection::Refused && s.shows(KEY) {
        setup.push(note("The game did not accept this passphrase. Copy the current one again.", true));
    }

    let mut status = Vec::new();
    if s.detail == Detail::ServiceOnly {
        status.push(note("Your status is set to show only the name of the app or site, so this shows only the name of the game.", false));
    } else {
        for (i, name) in ["First line", "Second line"].into_iter().enumerate() {
            let choice = |v: ScLine| Choice { value: v, label: line_label(v).to_string() };
            let choices = [ScLine::Activity, ScLine::Ship, ScLine::Area, ScLine::Place, ScLine::Contract, ScLine::Game, ScLine::Nothing].map(choice).to_vec();
            status.push(field(name, pick(choices, choice(source.options.lines[i]), move |v| Edit::StarCitizen(ScEdit::Line(i, v)))));
        }
        status.push(note("The exact place can help other players find you. A contract\u{2019}s name can give a place away too.", false));
        status.push(check("Show the time played", source.options.clock, true, |v| Edit::StarCitizen(ScEdit::Clock(v))));
    }
    vec![back_to_sources(), section(NAME, about), section("Setup", setup), section("Status", status)]
}
