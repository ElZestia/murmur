//! The controls that shape a track's status: shown for every source on Your status, and for one on its own page.

use super::Ctx;
use super::widgets::{Choice, check, field, note, pick, section};
use crate::Message;
use crate::presence::manual::Kind;
use crate::presence::{self, Service};
use crate::settings::prefs::Msg as Pref;
use crate::settings::{self, Detail, Edit, Line, Listen, Paused, Placeholder, Settings};
use crate::sources::Track;
use crate::ui::theme::{OFF, rgb, text_input_style};
use iced::widget::{Space, text, text_input};
use iced::{Element, Length};

/// The settings that shape a track's status, for every source or for one of them: `s` holds the values shown.
pub fn status_sections(title: &str, s: &Settings, ctx: &Ctx, service: &Service) -> Vec<Element<'static, Message>> {
    // The "After the type" options show each line as it would read now, so labels ignore paused state.
    let label_track = Track { paused: false, ..ctx.track.clone() };
    let lines: [String; 3] = presence::build(&label_track, s, &ctx.lookup, &ctx.app, service).map(|c| c.lines).unwrap_or_default();
    let pre = settings::prefixes(s, &ctx.track.artist, &ctx.track.album, if service.video { Kind::Watching } else { Kind::Listening }.verb());

    // Your status: the three lines, the word after the type, the prefixes and the progress bar
    let line_pick = |i: usize| {
        let options = settings::line_choices(i).into_iter().map(|l| Choice { value: l, label: settings::line_label(l).into() }).collect();
        let selected = Choice { value: s.lines[i], label: settings::line_label(s.lines[i]).into() };
        pick(options, selected, move |l: Line| Edit::Line(i, l))
    };
    let listen_opts = [Listen::First, Listen::Second, Listen::App]
        .map(|l| Choice { value: l, label: settings::listen_label(l, &lines, &ctx.app.name) })
        .to_vec();
    let listen_sel = Choice { value: s.listen, label: settings::listen_label(s.listen, &lines, &ctx.app.name) };
    let status = section(
        title,
        vec![
            field("First line", line_pick(0)),
            field("Second line", line_pick(1)),
            field("Third line", line_pick(2)),
            field("After the type", pick(listen_opts, listen_sel, Edit::Listen)),
            text("Discord writes the type for you: Listening to, Playing, Watching or Competing in. Only the first or second line, or the app's name, can follow it.").size(12).color(rgb(OFF)).into(),
            check("Write \"by\" before the artist or channel", s.by_prefix, pre.by, Edit::By),
            check("Write \"on\" before the album or series", s.on_prefix, pre.on, Edit::On),
            pre.note.as_deref().map_or(Space::new().into(), |n| note(n, false)),
            check("Show the progress bar", s.progress_bar, true, Edit::Progress),
        ],
    );

    // Detail: how much of the status reaches Discord at all
    let detail_opts = vec![
        Choice { value: Detail::Full, label: "Everything the status reports".into() },
        Choice { value: Detail::ServiceOnly, label: "Only the name of the app or site".into() },
    ];
    let detail_sel = Choice { value: s.detail, label: if s.detail == Detail::Full { "Everything the status reports" } else { "Only the name of the app or site" }.into() };
    let detail = section(
        "Detail shown",
        vec![
            field("Detail", pick(detail_opts, detail_sel, Edit::Detail)),
            note("With only the name, no title, cover, link, button or progress reaches Discord.", false),
        ],
    );

    // When paused: show it marked as paused (the default), or clear the status
    let paused_opts = vec![
        Choice { value: Paused::Keep, label: "Show as paused".into() },
        Choice { value: Paused::Clear, label: "Clear my status".into() },
    ];
    let paused_sel = Choice { value: s.paused, label: if s.paused == Paused::Clear { "Clear my status" } else { "Show as paused" }.into() };
    let paused = section("When paused", vec![field("Paused track", pick(paused_opts, paused_sel, Edit::Paused))]);

    // Links and buttons
    let url_ok = settings::button_ok(&s.button_text, &s.button_url);
    let button_typed = !s.button_text.is_empty() || !s.button_url.is_empty();
    let mut links_body: Vec<Element<'static, Message>> = vec![
        check("Clicking the title opens it", s.song_link, true, Edit::SongLink),
        check("Show the play button", s.play_button, true, Edit::PlayButton),
        field(
            "Button text",
            text_input("Up to 32 characters", &s.button_text).on_input(|v| Message::Prefs(Pref::Edit(Edit::ButtonText(v)))).width(Length::Fixed(270.0)).size(14.0).style(text_input_style).into(),
        ),
        field(
            "Button link",
            text_input("https://", &s.button_url).on_input(|v| Message::Prefs(Pref::Edit(Edit::ButtonUrl(v)))).width(Length::Fixed(270.0)).size(14.0).style(text_input_style).into(),
        ),
    ];
    if button_typed && !url_ok {
        links_body.push(note("Links must start with https://, and the button text must be 1 to 32 characters.", true));
    }
    let links = section("Links and buttons", links_body);

    vec![status, detail, paused, links]
}

pub fn cover_section(s: &Settings) -> Element<'static, Message> {
    // Missing cover
    let ph_opts = vec![
        Choice { value: Placeholder::AppIcon, label: "Show the app icon".into() },
        Choice { value: Placeholder::NoPicture, label: "Show no picture".into() },
    ];
    let ph_sel = Choice { value: s.placeholder, label: if s.placeholder == Placeholder::AppIcon { "Show the app icon" } else { "Show no picture" }.into() };
    section("When no cover is found", vec![field("Picture", pick(ph_opts, ph_sel, Edit::Placeholder))])
}
