//! The Sources list, and the page each music or video source gets. The browser extension and
//! games bring their own page (`sources::browser::page`, `sources::games::dota::page`).

use super::status::{cover_section, status_sections};
use super::widgets::{OVERRIDE_HELP, OVERRIDE_LABEL, back_to_sources, note, pill, rowed, section, source_row};
use super::{Ctx, Tab};
use crate::Message;
use crate::settings::prefs::Msg as Pref;
use crate::settings::{Edit, Settings, matches_search};
use crate::sources::games::dota::{self, Cfg};
use crate::sources::games::star_citizen;
use crate::sources::{self, Info, browser, desktop};
use crate::ui::theme::{INK, OFF, SEMIBOLD, rgb, text_input_style, toggler_style};
use iced::widget::{Space, column, container, row, text, text_input, toggler};
use iced::{Element, Length};

/// A source's switch, with its state and the button for its own page.
fn entry(name: &str, key: &'static str, s: &Settings, state: &str, color: [u8; 3], page: Tab) -> Element<'static, Message> {
    let toggle = toggler(s.shows(key)).label(name.to_string()).text_size(14.0).style(toggler_style).on_toggle(move |v| Message::Prefs(Pref::Edit(Edit::Show(key, v))));
    rowed(row![toggle, Space::new().width(Length::Fill), details(state, color, page)].align_y(iced::alignment::Vertical::Center).into())
}

/// A music or video source. The state says when it does not follow Your status.
fn track_entry(info: &Info, s: &Settings) -> Element<'static, Message> {
    let state = if s.overrides_global(info.key) { "Separate settings" } else { "" };
    entry(info.name, info.key, s, state, OFF, Tab::Source(info.key))
}

fn dota_entry(ctx: &Ctx) -> Element<'static, Message> {
    let s = &ctx.settings;
    let (state, color) = dota::page::summary(&ctx.dota.cfg, ctx.reports);
    // once set up, it says the same as the other sources
    let state = if ctx.dota.cfg == Cfg::Ready && !ctx.reports.port_taken && s.overrides_global(dota::KEY) { "Separate settings" } else { state };
    let color = if s.shows(dota::KEY) { color } else { OFF }; // a switched-off source asks for nothing
    entry(dota::NAME, dota::KEY, s, state, color, Tab::Dota)
}

fn star_citizen_entry(ctx: &Ctx) -> Element<'static, Message> {
    let (state, color) = star_citizen::page::summary(&ctx.settings, ctx.star_citizen);
    entry(star_citizen::NAME, star_citizen::KEY, &ctx.settings, state, color, Tab::StarCitizen)
}

/// A quiet line of state and the button that opens a source's own page.
fn details(state: &str, color: [u8; 3], page: Tab) -> Element<'static, Message> {
    row![text(state.to_string()).size(12).color(rgb(color)), pill("Details", Message::Tab(page))].spacing(12).align_y(iced::alignment::Vertical::Center).into()
}

/// A labelled group of rows inside a section.
fn group(title: &str, rows: Vec<Element<'static, Message>>) -> Element<'static, Message> {
    // the space above sets each group apart from the one before it
    container(column![text(title.to_string()).size(12).font(SEMIBOLD).color(rgb(OFF)), column(rows)].spacing(6)).padding(iced::Padding { top: 16.0, ..Default::default() }).into()
}

/// What may reach Discord: searchable switches, grouped by where they play.
pub fn list(ctx: &Ctx) -> Element<'static, Message> {
    let s = &ctx.settings;
    let found = |name: &str| matches_search(name, &ctx.search);
    let total = sources::all().count();
    let on_count = sources::all().filter(|(key, _)| s.shows(key)).count();
    let apps: Vec<_> = desktop::APPS.iter().filter(|a| found(a.info.name)).map(|a| track_entry(a.info, s)).collect();
    let mut sites: Vec<_> = browser::SITES.iter().filter(|site| found(site.info.name)).map(|site| track_entry(&site.info, s)).collect();
    let mut games = Vec::new();
    if found(dota::NAME) {
        games.push(dota_entry(ctx));
    }
    if found(star_citizen::NAME) {
        games.push(star_citizen_entry(ctx));
    }
    let search = text_input("Search apps and sites", &ctx.search).on_input(Message::SourceSearch).size(14.0).style(text_input_style).width(Length::Fill);
    let mut sources_body: Vec<Element<'static, Message>> = vec![
        text(format!("{on_count} of {total} on")).size(12).color(rgb(OFF)).into(),
        note("A switched-off app or site never reaches Discord. Sites also need to be on in the extension's options.", false),
        container(search).padding(iced::Padding { top: 6.0, ..Default::default() }).into(),
    ];
    if apps.is_empty() && games.is_empty() && sites.is_empty() {
        sources_body.push(note(&format!("No app or site matches \"{}\".", ctx.search.trim()), false));
    }
    if !apps.is_empty() {
        sources_body.push(group("Desktop app", apps));
    }
    if !games.is_empty() {
        sources_body.push(group("Games", games));
    }
    if !sites.is_empty() {
        let extension = row![text("Browser extension").size(14).color(rgb(INK)), Space::new().width(Length::Fill), details("Needed for every site", OFF, Tab::Browser)];
        sites.insert(0, rowed(extension.align_y(iced::alignment::Vertical::Center).into()));
        sources_body.push(group("Browser sites", sites));
    }
    section("Sources", sources_body)
}

/// Sends a settings change to one source's own options instead of the global ones.
fn only_for(key: &'static str, m: Message) -> Message {
    match m {
        Message::Prefs(Pref::Edit(edit)) => Message::Prefs(Pref::Edit(Edit::For(key, Box::new(edit)))),
        other => other,
    }
}

/// A music or video source's own page: whether it shows, and its own status settings when it keeps them.
pub fn page(key: &'static str, ctx: &Ctx) -> Vec<Element<'static, Message>> {
    let s = &ctx.settings;
    let info = sources::info(key);
    let overrides = s.overrides_global(key);
    let show = source_row("Show on Discord", s.shows(key), move |v| Edit::Show(key, v));
    let help = if overrides { OVERRIDE_HELP } else { "It follows Your status now. Turn this on to change it here without touching the other sources." };
    let mut page = vec![
        back_to_sources(),
        section(info.name, vec![show, source_row(OVERRIDE_LABEL, overrides, move |v| Edit::OverrideGlobal(key, v)), note(help, false)]),
    ];
    if overrides {
        let shown = s.for_source(key);
        let mut sections = status_sections("Status", &shown, ctx, &info.service());
        sections.push(cover_section(&shown));
        // the same controls as Your status, with each change sent to this source instead
        page.extend(sections.into_iter().map(|e| e.map(move |m| only_for(key, m))));
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_on_a_sources_page_stays_with_that_source() {
        // toggles have no text the simulator can click, so this checks the routing itself
        match only_for("netflix", Message::Prefs(Pref::Edit(Edit::Progress(false)))) {
            Message::Prefs(Pref::Edit(Edit::For("netflix", e))) => assert_eq!(*e, Edit::Progress(false)),
            other => panic!("{other:?}"),
        }
        assert!(matches!(only_for("netflix", Message::Tab(Tab::Sources)), Message::Tab(Tab::Sources)));
    }
}
