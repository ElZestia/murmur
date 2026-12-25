//! The Dota 2 page under Sources: choose the game folder, create the config, then see reports arrive.
//! Only the next step carries the amber button.

use super::{Cfg, DotaEdit, DotaLine, DotaOptions, KEY, Match, Msg, NAME, PORT, Reports, Setup, cfg_path, show};
use crate::Message;
use crate::settings::prefs::Msg as Pref;
use crate::settings::{self, Detail, Edit, Listen, Settings};
use crate::ui::settings::widgets::{Choice, OVERRIDE_HELP, OVERRIDE_LABEL, back_to_sources, check, field, note, pick, pill, primary_pill, rowed, section, source_row};
use crate::ui::theme::{ACCENT, INK, OFF, RED, rgb, text_input_style};
use iced::alignment::Vertical;
use iced::widget::text::Wrapping;
use iced::widget::{column, row, text, text_input};
use iced::widget::container;
use iced::{Element, Length, Padding};
use std::path::Path;

/// One line of state for the Sources list, and its colour.
pub fn summary(cfg: &Cfg, reports: Reports) -> (&'static str, [u8; 3]) {
    match cfg {
        _ if reports.port_taken => ("Cannot receive reports", RED),
        Cfg::NoFolder | Cfg::Missing => ("Needs setup", ACCENT),
        Cfg::Outdated => ("Config out of date", ACCENT),
        Cfg::FolderGone => ("Game folder not found", RED),
        Cfg::Failed(_) => ("Config not written", RED),
        Cfg::Ready if reports.live() => ("Receiving reports", OFF),
        Cfg::Ready => ("Set up", OFF),
    }
}

/// A path that may wrap after each folder. The invisible spaces are for display only.
fn breakable(path: impl std::fmt::Display) -> String {
    path.to_string().replace(['\\', '/'], &format!("{}\u{200B}", std::path::MAIN_SEPARATOR))
}

/// A setup step: its name, where it stands, a line of help, and the action when there is one.
struct Step {
    name: &'static str,
    state: String,
    color: [u8; 3],
    help: String,
    action: Option<Element<'static, Message>>,
}

fn step(s: Step) -> Element<'static, Message> {
    let mut words = column![text(s.state).size(14).color(rgb(s.color)).wrapping(Wrapping::WordOrGlyph)].spacing(3).width(Length::Fill);
    if !s.help.is_empty() {
        words = words.push(text(s.help).size(12).color(rgb(OFF)).wrapping(Wrapping::WordOrGlyph));
    }
    // under the words, so a long path keeps the full width beside the preview
    if let Some(action) = s.action {
        words = words.push(container(action).padding(Padding { top: 6.0, ..Default::default() }));
    }
    rowed(row![text(s.name).size(13).color(rgb(OFF)).width(Length::Fixed(130.0)), words].spacing(10).align_y(Vertical::Top).into())
}

fn folder_step(dir: &str, setup: &Setup) -> Step {
    let browse = Message::Dota(Msg::Browse);
    let (state, color, help, action) = match (&setup.cfg, &setup.found) {
        (Cfg::NoFolder, Some(found)) => {
            let choose = row![primary_pill("Use this folder", Message::Dota(Msg::Picked(Some(found.clone())))), pill("Browse", browse)].spacing(8);
            ("Not chosen yet".into(), INK, format!("Steam lists one at {}", breakable(found.display())), choose.into())
        }
        (Cfg::NoFolder, None) => {
            ("Not chosen yet".into(), INK, "Choose the \u{201c}dota 2 beta\u{201d} folder, or the Steam library that holds it.".into(), primary_pill("Choose folder", browse))
        }
        (Cfg::FolderGone, _) => (breakable(dir), RED, "Dota 2 is no longer in this folder. Choose where it is now.".into(), primary_pill("Choose folder", browse)),
        _ => (breakable(dir), INK, String::new(), pill("Change", browse)),
    };
    Step { name: "Game folder", state, color, help, action: Some(action) }
}

fn config_step(cfg: &Cfg) -> Step {
    let write = |label: &str| Some(primary_pill(label, Message::Dota(Msg::WriteConfig)));
    let (state, color, help, action) = match cfg {
        Cfg::NoFolder | Cfg::FolderGone => ("Choose the game folder first".into(), OFF, String::new(), None),
        Cfg::Missing => ("Not created yet".into(), INK, "Adds one small file that tells Dota 2 to report your match to Murmur.".into(), write("Create config")),
        Cfg::Outdated => ("Out of date".into(), INK, "It does not match Murmur\u{2019}s current token or settings, so reports may be ignored.".into(), write("Update config")),
        Cfg::Failed(e) => ("Could not write the config".into(), RED, format!("{e}. Check that you can save files in the game folder."), write("Try again")),
        Cfg::Ready => ("In place".into(), INK, breakable(cfg_path(Path::new("")).display()), None),
    };
    Step { name: "Config", state, color, help, action }
}

fn reports_step(cfg: &Cfg, reports: Reports, shown: bool) -> Step {
    let (state, color, help) = match reports.since {
        _ if reports.port_taken => {
            ("Cannot receive reports".into(), RED, format!("Another program is using port {}. Close it, then restart Murmur.", PORT))
        }
        // reports with the right token are the truth, whatever the config on disk says
        Some(_) if reports.live() && shown => ("Receiving reports".into(), ACCENT, "Your match can show on Discord while you play.".into()),
        Some(_) if reports.live() => ("Receiving reports".into(), INK, "Matches are switched off above, so none reach Discord.".into()),
        _ if *cfg != Cfg::Ready => ("Waiting for the config".into(), OFF, String::new()),
        Some(d) => (format!("Last report {} min ago", (d.as_secs() / 60).max(1)), INK, "Reports start again when Dota 2 is running.".into()),
        None => ("None yet".into(), INK, "Restart Dota 2 if it is open, then start a match. The game reads the config only when it starts.".into()),
    };
    Step { name: "Reports", state, color, help, action: None }
}

fn line_label(line: DotaLine) -> &'static str {
    match line {
        DotaLine::Hero => "Hero",
        DotaLine::HeroScore => "Hero, level and score",
        DotaLine::LevelScore => "Level and score",
        DotaLine::Level => "Level",
        DotaLine::Score => "Score",
        DotaLine::TeamScore => "Team score",
        DotaLine::LastHits => "Last hits",
        DotaLine::Gpm => "GPM",
        DotaLine::LastHitsGpm => "Last hits and GPM",
        DotaLine::Team => "Team",
        DotaLine::Game => "Name of the game",
        DotaLine::Nothing => "Nothing",
    }
}

/// Dota 2's own status settings, in a match's terms.
fn status(options: &DotaOptions, game: &Match) -> Element<'static, Message> {
    let choice = |v: Detail| Choice { value: v, label: if v == Detail::Full { "Everything chosen below" } else { "Only the name of the game" }.into() };
    let detail = pick(vec![choice(Detail::Full), choice(Detail::ServiceOnly)], choice(options.detail), |v| Edit::Dota(DotaEdit::Detail(v)));
    let mut rows = vec![field("Detail", detail), check("Show Dota 2 in the main menu, when nothing else shows", options.menu, true, |v| Edit::Dota(DotaEdit::Menu(v)))];
    if options.detail == Detail::ServiceOnly {
        rows.push(note("Your hero, score, clock and button stay off Discord.", false));
        return section("Status", rows);
    }
    for (i, name) in ["First line", "Second line"].into_iter().enumerate() {
        let choice = |v: DotaLine| Choice { value: v, label: line_label(v).to_string() };
        let choices = [DotaLine::Hero, DotaLine::HeroScore, DotaLine::LevelScore, DotaLine::Level, DotaLine::Score, DotaLine::TeamScore, DotaLine::LastHits, DotaLine::Gpm, DotaLine::LastHitsGpm, DotaLine::Team, DotaLine::Game, DotaLine::Nothing].map(choice).to_vec();
        rows.push(field(name, pick(choices, choice(options.lines[i]), move |v| Edit::Dota(DotaEdit::Line(i, v)))));
    }
    let lines = show(game, options, 0).1.lines;
    let choice = |v: Listen| Choice { value: v, label: settings::listen_label(v, &lines, NAME) };
    rows.push(field("After Playing", pick([Listen::First, Listen::Second, Listen::App].map(choice).to_vec(), choice(options.listen), |v| Edit::Dota(DotaEdit::Listen(v)))));
    rows.push(note("Before the horn and after the match, scores give way to what is happening, such as Picking a hero or Won. Last hits and GPM update every 15 seconds.", false));
    rows.push(check("Show the match clock", options.clock, true, |v| Edit::Dota(DotaEdit::Clock(v))));
    rows.push(check("Say when I am dead", options.dead, true, |v| Edit::Dota(DotaEdit::Dead(v))));
    rows.push(check("Show the hero picture", options.picture, true, |v| Edit::Dota(DotaEdit::Picture(v))));
    let input = |hint: &str, value: &str, edit: fn(String) -> DotaEdit| {
        text_input(hint, value).on_input(move |v| Message::Prefs(Pref::Edit(Edit::Dota(edit(v))))).width(Length::Fixed(270.0)).size(14.0).style(text_input_style).into()
    };
    rows.push(field("Button text", input("Up to 32 characters", &options.button_text, DotaEdit::ButtonText)));
    rows.push(field("Button link", input("https://", &options.button_url, DotaEdit::ButtonUrl)));
    let typed = !options.button_text.is_empty() || !options.button_url.is_empty();
    if typed && !settings::button_ok(&options.button_text, &options.button_url) {
        rows.push(note("Links must start with https://, and the button text must be 1 to 32 characters.", true));
    }
    section("Status", rows)
}

pub fn page(s: &Settings, setup: &Setup, reports: Reports, game: &Match) -> Vec<Element<'static, Message>> {
    let mut steps = vec![step(folder_step(&s.sources.dota2.dir, setup))];
    if let Some(bad) = &setup.bad_pick {
        steps.push(note(&format!("Dota 2 is not in {}. Choose the folder named \u{201c}dota 2 beta\u{201d}, inside steamapps, common.", bad.display()), true));
    }
    steps.push(step(config_step(&setup.cfg)));
    steps.push(step(reports_step(&setup.cfg, reports, s.shows(KEY))));
    let overrides = s.overrides_global(KEY);
    let help = if overrides { OVERRIDE_HELP } else { "It follows Your status now: the hero is the title, level and score the artist, and the team the album. Turn this on to change it here." };
    let mut page = vec![
        back_to_sources(),
        section(
            NAME,
            vec![
                source_row("Show on Discord", s.shows(KEY), |v| Edit::Show(KEY, v)),
                note("A match takes priority over music and custom statuses.", false),
                source_row(OVERRIDE_LABEL, overrides, |v| Edit::OverrideGlobal(KEY, v)),
                note(help, false),
            ],
        ),
        section("Setup", steps),
    ];
    if overrides {
        page.push(status(&s.sources.dota2.options, game));
    }
    page
}
