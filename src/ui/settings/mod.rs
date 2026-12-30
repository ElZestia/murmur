//! Settings window: the form on the left and a live preview of what friends see on the right.

mod about;
mod custom;
mod lookup;
mod preview;
mod sources;
mod status;
pub mod widgets;

use crate::Message;
use crate::discord::Me;
use crate::media::cover::Lookup;
use crate::presence::manual::{self, Draft};
use crate::presence::{self, AppInfo, Card};
use crate::settings::update::Updates;
use crate::settings::{Detail, Settings};
use crate::sources::desktop::apple_music;
use crate::sources::games::dota;
use crate::sources::{Info, Track, browser};
use crate::ui::shell::TITLEBAR;
use crate::ui::theme::{INK, OFF, PAPER, PAPER2, PAPER3, SEMIBOLD, rgb};
use iced::widget::image::Handle;
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Background, Border, Element, Length, Padding};
use preview::preview;
use status::status_sections;
use widgets::{note, panel, section};

/// The pages of the Settings window, listed in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Status,
    Custom,
    Editor, // a sub page of Custom status, open while a status is being written
    Sources,
    Browser, // detail pages of Sources, opened from its Details buttons
    Dota,
    Source(&'static str), // a music or video source, by its settings key
    Lookup,
    About,
}

const TABS: [(Tab, &str); 5] = [
    (Tab::Status, "Your status"),
    (Tab::Custom, "Custom status"),
    (Tab::Sources, "Sources"),
    (Tab::Lookup, "Song lookup"),
    (Tab::About, "About"),
];

fn sidebar(current: Tab) -> Element<'static, Message> {
    // the status editor is a sub menu under Custom status
    let mut entries: Vec<(Tab, &'static str, f32)> = Vec::new();
    for (tab, name) in TABS {
        entries.push((tab, name, 12.0));
        if tab == Tab::Custom {
            entries.push((Tab::Editor, "Status editor", 28.0));
        }
    }
    let items: Vec<Element<'static, Message>> = entries
        .into_iter()
        .map(|(tab, name, indent)| {
            // a source's detail page belongs to Sources
            let on = tab == current || (tab == Tab::Sources && matches!(current, Tab::Browser | Tab::Dota | Tab::Source(_)));
            button(text(name).size(13).font(if on { SEMIBOLD } else { iced::Font::DEFAULT }).color(rgb(if on { INK } else { OFF })))
                .width(Length::Fill)
                .padding([8.0, indent])
                .on_press(Message::Tab(tab))
                .style(move |_, status| button::Style {
                    background: (on || status == button::Status::Hovered).then(|| Background::Color(rgb(PAPER3))),
                    text_color: rgb(INK),
                    border: Border { radius: 10.0.into(), ..Default::default() },
                    ..Default::default()
                })
                .into()
        })
        .collect();
    container(column(items).spacing(2).padding(12)).padding(Padding::default().top(TITLEBAR)).width(Length::Fixed(200.0)).height(Length::Fill).style(|_| panel(PAPER2, 0.0)).into()
}

/// Your Discord profile for the preview. `me` is `None` until Discord has been reached once.
pub struct Who {
    pub me: Option<Me>,
    pub avatar: Option<Handle>,
}

/// Everything the window draws, owned so the view needs no borrows.
pub struct Ctx {
    pub settings: Settings,
    pub tab: Tab,
    pub app: AppInfo,
    pub lookup: Lookup,
    pub cover: Option<Handle>,
    pub region: Option<String>,
    pub track: Track, // the playing track, or a sample when nothing plays
    pub who: Who,
    pub backdrop: Option<(Handle, f32)>, // the blurred cover and its scrim, behind the preview
    pub search: String,                  // the Sources search box
    pub manual: Option<Card>,            // the saved status on show now, which replaces the track
    pub showing: String,                 // what the custom status is doing, in words
    pub draft: Option<Draft>,            // the status open in the editor
    pub dota: dota::Setup,               // Dota 2's folder and config
    pub reports: dota::Reports,          // whether Dota 2 reports arrive
    pub game: dota::Match,               // the match on now, or a sample
    pub updates: Updates,                // what the update check knows
}

pub fn view(ctx: Ctx) -> Element<'static, Message> {
    let s = &ctx.settings;
    let page: Vec<Element<'static, Message>> = match ctx.tab {
        Tab::Status => {
            let mut page = status_sections("Your status", s, &ctx, &apple_music::INFO.service());
            // changes here do not reach these, so say so before anyone wonders
            let overriding: Vec<&str> = crate::sources::all().filter(|(key, _)| s.overrides_global(key)).map(|(_, name)| name).collect();
            if !overriding.is_empty() {
                page.insert(0, note(&format!("Not used by {}, which use separate settings in Sources.", overriding.join(", ")), false));
            }
            page
        }
        Tab::Custom => custom::page(&ctx),
        Tab::Editor => match &ctx.draft {
            Some(d) => vec![custom::editor(d)],
            None => vec![section("Status editor", vec![note("No status is open. Use New status or Edit in Custom status.", false)])],
        },
        Tab::Sources => vec![self::sources::list(&ctx)],
        Tab::Browser => browser::page::page(s),
        Tab::Dota => dota::page::page(s, &ctx.dota, ctx.reports, &ctx.game),
        Tab::Source(key) => self::sources::page(key, &ctx),
        Tab::Lookup => lookup::page(&ctx),
        Tab::About => about::page(&ctx),
    };
    let form = scrollable(column(page).spacing(22).padding(20).width(Length::Fill)).width(Length::Fill).height(Length::Fill);
    let form = container(form).padding(Padding::default().top(TITLEBAR)).width(Length::Fill).height(Length::Fill).style(|_| panel(PAPER, 0.0));

    let mut body = row![sidebar(ctx.tab), form].spacing(0).height(Length::Fill);
    // the preview belongs to the pages that shape a status
    if !matches!(ctx.tab, Tab::Sources | Tab::Browser | Tab::Lookup | Tab::About) {
        let track_card = |s: &Settings, info: &Info| presence::build(&ctx.track, s, &ctx.lookup, &ctx.app, &info.service());
        let (card, cover, backdrop) = match ctx.tab {
            // the editor previews its draft, even before it is saved
            Tab::Custom | Tab::Editor => {
                let card = match &ctx.draft {
                    Some(d) => Some(presence::manual_card(&d.preset, &ctx.app, 0.0, manual::Clock::Off)),
                    None => ctx.manual.clone(),
                };
                (card, None, None)
            }
            // a source's page previews that source, whatever is on Discord now
            Tab::Source(key) => (track_card(&s.for_source(key), crate::sources::info(key)), ctx.cover, ctx.backdrop),
            Tab::Dota => {
                let options = s.dota_options();
                // the cover here is the hero, which these choices keep off Discord
                let hero = options.picture && options.detail == Detail::Full;
                (Some(dota::show(&ctx.game, &options, manual::now_ms()).1), ctx.cover.filter(|_| hero), ctx.backdrop.filter(|_| hero))
            }
            // a saved status on show replaces the track, so the preview shows that instead
            _ if ctx.manual.is_some() => (ctx.manual.clone(), None, None),
            _ => (track_card(s, &apple_music::INFO), ctx.cover, ctx.backdrop),
        };
        body = body.push(preview(card, &ctx.app, cover, &ctx.track, &ctx.who, backdrop));
    }
    body.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::prefs::Msg as Pref;
    use crate::settings::update;

    fn ctx(tab: Tab, cfg: dota::Cfg) -> Ctx {
        Ctx {
            settings: Settings::default(),
            tab,
            app: AppInfo { id: String::new(), name: "Apple Music".into(), icon: None },
            lookup: Lookup::default(),
            cover: None,
            region: None,
            track: Track { title: "Song".into(), artist: "Artist".into(), album: "Album".into(), duration: 10.0, position: 0.0, paused: false, ..Default::default() },
            who: Who { me: None, avatar: None },
            backdrop: None,
            search: String::new(),
            manual: None,
            showing: String::new(),
            draft: None,
            dota: dota::Setup { cfg, found: None, bad_pick: None },
            reports: dota::Reports { since: None, port_taken: false },
            game: dota::Match::sample(manual::now_ms()),
            updates: Updates::default(),
        }
    }

    /// Draws the window without opening one, clicks some text and returns the messages.
    fn click(ctx: Ctx, target: &str) -> Vec<Message> {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), (940.0, 900.0), view(ctx));
        ui.click(target).unwrap_or_else(|e| panic!("{target}: {e}"));
        ui.into_messages().collect()
    }

    #[test]
    fn a_source_opens_its_own_page_and_comes_back() {
        use dota::Cfg;
        let mut list = ctx(Tab::Sources, Cfg::NoFolder);
        list.search = "dota".into();
        assert!(matches!(click(list, "Details")[..], [Message::Tab(Tab::Dota)]));
        let mut list = ctx(Tab::Sources, Cfg::NoFolder);
        list.search = "apple".into();
        assert!(matches!(click(list, "Details")[..], [Message::Tab(Tab::Source(apple_music::KEY))]));
        assert!(matches!(click(ctx(Tab::Dota, Cfg::NoFolder), "Back to Sources")[..], [Message::Tab(Tab::Sources)]));
    }

    #[test]
    fn dota_setup_offers_the_next_step_only() {
        use dota::{Cfg, Msg};
        assert!(matches!(click(ctx(Tab::Dota, Cfg::NoFolder), "Choose folder")[..], [Message::Dota(Msg::Browse)]));
        assert!(matches!(click(ctx(Tab::Dota, Cfg::Missing), "Create config")[..], [Message::Dota(Msg::WriteConfig)]));
        assert!(matches!(click(ctx(Tab::Dota, Cfg::Outdated), "Update config")[..], [Message::Dota(Msg::WriteConfig)]));
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), (940.0, 900.0), view(ctx(Tab::Dota, Cfg::NoFolder)));
        assert!(ui.find("Create config").is_err(), "no config before a folder is chosen");
    }

    fn found(tag: &str) -> Updates {
        let latest = update::parse_release(&format!(r#"{{"tag_name": "{tag}", "draft": false, "prerelease": false}}"#)).unwrap();
        Updates { latest: Some(latest), checked: Some(chrono::Local::now()), ..Default::default() }
    }

    fn about(updates: Updates) -> Ctx {
        Ctx { updates, ..ctx(Tab::About, dota::Cfg::NoFolder) }
    }

    #[test]
    fn about_checks_by_hand_and_offers_the_release_only_when_newer() {
        use update::Msg;
        assert!(matches!(click(about(Updates::default()), "Check for updates")[..], [Message::Update(Msg::Check)]));
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), (940.0, 900.0), view(about(found("v0.1.1"))));
        assert!(ui.find("View release").is_err(), "the installed version is the latest");
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), (940.0, 900.0), view(about(found("v99.0.0"))));
        assert!(ui.find("99.0.0 (newer)").is_ok());
        assert!(matches!(click(about(found("v99.0.0")), "View release")[..], [Message::Update(Msg::OpenRelease)]));
    }

    #[test]
    fn about_shows_a_failure_and_a_running_check() {
        // shortcut: iced_test cannot find a toggler by its label, so the switch is covered by the Edit test in settings/mod.rs
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), (940.0, 900.0), view(about(Updates { error: Some("Could not reach GitHub: offline".into()), ..Default::default() })));
        assert!(ui.find("Could not reach GitHub: offline").is_ok());
        assert!(ui.find("Check for updates").is_ok(), "the error leaves the button there to retry");
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), (940.0, 900.0), view(about(Updates { checking: true, ..Default::default() })));
        assert!(ui.find("Check for updates").is_err(), "no second check while one runs");
    }

    #[test]
    fn the_extension_page_offers_the_download_and_the_token() {
        use dota::Cfg;
        assert!(matches!(click(ctx(Tab::Browser, Cfg::NoFolder), "Download extension")[..], [Message::Prefs(Pref::GetExtension)]));
        assert!(matches!(click(ctx(Tab::Browser, Cfg::NoFolder), "Copy")[..], [Message::Prefs(Pref::CopyToken)]));
    }
}
