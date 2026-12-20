//! Settings window: the form on the left and a live preview of what friends see on the right.

use crate::color::PLUM;
use crate::cover::{Lookup, STOREFRONTS};
use crate::manual::{self, Draft, Field, Kind, Timing};
use crate::discord::Me;
use crate::prefs::{ManualMsg, Msg as Pref};
use crate::presence::{self, AppInfo, Card};
use crate::settings::{self, CustomWhen, Detail, Edit, Line, Listen, Paused, Placeholder, Settings};
use crate::source::Track;
use crate::style::{checkbox_style, menu_style, pick_style, text_input_style, toggler_style};
use crate::ui_main::{rgb, ACCENT, ACCENT_INK, INK, OFF, PAPER, PAPER2, PAPER3, RED, RULE, SEMIBOLD};
use crate::Message;
use iced::widget::image::Handle;
use iced::widget::{button, checkbox, column, container, image, pick_list, progress_bar, row, scrollable, stack, text, text_input, toggler, Space};
use iced::{Background, Border, Color, Element, Length};

// Discord's own palette, so the preview reads as Discord rather than as this app
const CARD: [u8; 3] = [0x1E, 0x1F, 0x22];
const DC_LINE: [u8; 3] = [0x4E, 0x50, 0x58];
const DC_SUB: [u8; 3] = [0xB5, 0xBA, 0xC1];
const DC_STRONG: [u8; 3] = [0xF2, 0xF3, 0xF5];

/// The pages of the Settings window, listed in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Status,
    Custom,
    Editor, // a sub page of Custom status, open while a status is being written
    Sources,
    Lookup,
}

const TABS: [(Tab, &str); 4] = [
    (Tab::Status, "Your status"),
    (Tab::Custom, "Custom status"),
    (Tab::Sources, "Sources"),
    (Tab::Lookup, "Song lookup"),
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
            let on = tab == current;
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
    container(column(items).spacing(2).padding(12)).width(Length::Fixed(200.0)).height(Length::Fill).style(|_| panel(PAPER2, 0.0)).into()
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
}

/// One option in a pick list: the value and the text shown for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice<T> {
    pub value: T,
    pub label: String,
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

fn panel(fill: [u8; 3], radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(rgb(fill))),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    }
}

fn pick<T: Clone + PartialEq + 'static>(options: Vec<Choice<T>>, selected: Choice<T>, on: impl Fn(T) -> Edit + 'static) -> Element<'static, Message> {
    pick_list(options, Some(selected), move |c: Choice<T>| Message::Prefs(Pref::Edit(on(c.value)))).width(Length::Fixed(270.0)).text_size(14.0).style(pick_style).menu_style(menu_style).into()
}

fn check(label: &str, on: bool, enabled: bool, edit: fn(bool) -> Edit) -> Element<'static, Message> {
    rowed(checkbox(on).label(label.to_string()).text_size(14.0).style(checkbox_style).on_toggle_maybe(enabled.then_some(move |v| Message::Prefs(Pref::Edit(edit(v))))).into())
}

fn note(s: &str, error: bool) -> Element<'static, Message> {
    container(text(s.to_string()).size(12).color(rgb(if error { RED } else { OFF }))).padding([4, 0]).into()
}

/// A setting on its own hairline, like each row of the prototype.
fn rowed(e: Element<'static, Message>) -> Element<'static, Message> {
    let hairline = container(Space::new().height(1.0)).width(Length::Fill).style(|_| panel(RULE, 0.0));
    column![hairline, container(e).padding([8, 0])].into()
}

fn field(label: &str, control: Element<'static, Message>) -> Element<'static, Message> {
    rowed(row![text(label.to_string()).size(13).color(rgb(OFF)).width(Length::Fixed(130.0)), control].spacing(10).align_y(iced::alignment::Vertical::Center).into())
}

fn section(title: &str, body: Vec<Element<'static, Message>>) -> Element<'static, Message> {
    column![text(title.to_string()).size(16).font(SEMIBOLD).color(rgb(INK)), column(body)].spacing(8).into()
}

/// A quiet pill button for an action inside a setting.
fn pill(label: &str, on_press: Message) -> Element<'static, Message> {
    button(text(label.to_string()).size(12).color(rgb(INK)))
        .on_press(on_press)
        .padding([6, 14])
        .style(|_, status| button::Style {
            background: Some(Background::Color(rgb(if status == button::Status::Hovered { RULE } else { PAPER3 }))),
            text_color: rgb(INK),
            border: Border { radius: 999.0.into(), width: 1.0, color: rgb(RULE) },
            ..Default::default()
        })
        .into()
}

fn store_label(code: &str, region: Option<&str>) -> String {
    match (code, region) {
        ("auto", Some(r)) => format!("Your computer's region ({})", r.to_uppercase()),
        ("auto", None) => "Your computer's region (not known, uses US)".into(),
        (code, _) => code.to_uppercase(),
    }
}

/// One source on its own row: a toggle, on while it may reach Discord.
fn source_row(label: &str, on: bool, edit: impl Fn(bool) -> Edit + 'static) -> Element<'static, Message> {
    rowed(toggler(on).label(label.to_string()).text_size(14.0).style(toggler_style).on_toggle(move |v| Message::Prefs(Pref::Edit(edit(v)))).into())
}

/// A message for the custom status page.
fn man(m: ManualMsg) -> Message {
    Message::Prefs(Pref::Manual(m))
}

/// The main step of a group: a filled pill in the amber accent.
fn primary_pill(label: &str, on_press: Message) -> Element<'static, Message> {
    button(text(label.to_string()).size(12).font(SEMIBOLD).color(rgb(ACCENT_INK)))
        .on_press(on_press)
        .padding([6, 14])
        .style(|_, status| button::Style {
            background: Some(Background::Color(rgb(if status == button::Status::Hovered { INK } else { ACCENT }))),
            text_color: rgb(ACCENT_INK),
            border: Border { radius: 999.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// A plain text action for the quieter steps, such as Delete or Cancel. It lights up on hover.
fn text_action(label: &str, on_press: Message, color: [u8; 3]) -> Element<'static, Message> {
    button(text(label.to_string()).size(12).color(rgb(color)))
        .on_press(on_press)
        .padding([6, 8])
        .style(move |_, status| button::Style {
            background: None,
            text_color: if status == button::Status::Hovered { rgb(INK) } else { rgb(color) },
            border: Border { radius: 999.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// A labelled group of rows inside a section.
fn group(title: &str, rows: Vec<Element<'static, Message>>) -> Element<'static, Message> {
    column![text(title.to_string()).size(12).font(SEMIBOLD).color(rgb(OFF)), column(rows)].spacing(4).into()
}

/// A pick list that sends a message instead of a setting.
fn pick_msg<T: Clone + PartialEq + 'static>(options: Vec<Choice<T>>, selected: Option<Choice<T>>, on: impl Fn(T) -> Message + 'static) -> Element<'static, Message> {
    pick_list(options, selected, move |c: Choice<T>| on(c.value)).width(Length::Fixed(270.0)).text_size(14.0).style(pick_style).menu_style(menu_style).into()
}

/// A text box in the status editor that sends each change.
fn draft_input(placeholder: &str, value: &str, on: impl Fn(String) -> Field + 'static) -> Element<'static, Message> {
    text_input(placeholder, value).on_input(move |v| man(ManualMsg::Field(on(v)))).width(Length::Fixed(270.0)).size(14.0).style(text_input_style).into()
}

/// The status editor, in sections: identity, text, images, time and buttons. The save actions sit at the foot.
fn editor(d: &Draft) -> Element<'static, Message> {
    let p = &d.preset;
    let title = match &d.original {
        Some(name) => format!("Editing {name}"),
        None => "New status".to_string(),
    };
    let kind_opts: Vec<Choice<Kind>> = Kind::ALL.iter().map(|&k| Choice { value: k, label: k.verb().to_string() }).collect();
    let kind_sel = Choice { value: p.kind, label: p.kind.verb().to_string() };
    let timing_opts: Vec<Choice<Timing>> = Timing::ALL.iter().map(|&t| Choice { value: t, label: t.label().to_string() }).collect();
    let timing_sel = Choice { value: p.timing, label: p.timing.label().to_string() };
    let timing_pick = pick_msg(timing_opts, Some(timing_sel), |t| man(ManualMsg::Field(Field::Timing(t))));

    let identity = section(
        "Identity",
        vec![
            field("Name", draft_input("Up to 64 characters", &p.name, Field::Name)),
            field("Application id", draft_input("17 to 20 digits", &p.app_id, Field::AppId)),
            note("Create an application at discord.com/developers. Its name is the title on Discord.", false),
        ],
    );
    let text_sec = section(
        "Text",
        vec![
            field("Type", pick_msg(kind_opts, Some(kind_sel), |k| man(ManualMsg::Field(Field::Kind(k))))),
            field("First line", draft_input("Up to 128 characters", &p.lines[0], |v| Field::Line(0, v))),
            field("Second line", draft_input("Up to 128 characters", &p.lines[1], |v| Field::Line(1, v))),
        ],
    );
    let images = section(
        "Images",
        vec![
            field("Large image", draft_input("https:// or asset name", &p.large_image, Field::LargeImage)),
            field("Large image text", draft_input("", &p.large_text, Field::LargeText)),
            field("Small image", draft_input("https:// or asset name", &p.small_image, Field::SmallImage)),
            field("Small image text", draft_input("", &p.small_text, Field::SmallText)),
        ],
    );
    let mut time_rows: Vec<Element<'static, Message>> = vec![field("Time shown", timing_pick)];
    if matches!(p.timing, Timing::Since | Timing::Until) {
        time_rows.push(field("Time", draft_input("YYYY-MM-DD HH:MM", &p.moment, Field::Moment)));
        time_rows.push(note("On this computer's clock, for example 2026-12-20 20:30.", false));
    }
    let time_sec = section("Time", time_rows);
    let mut button_rows: Vec<Element<'static, Message>> = Vec::new();
    for (i, b) in p.buttons.iter().enumerate() {
        button_rows.push(field(&format!("Button {}", i + 1), draft_input("Up to 32 characters", &b.label, move |v| Field::ButtonLabel(i, v))));
        button_rows.push(field(&format!("Button {} address", i + 1), draft_input("https://", &b.url, move |v| Field::ButtonUrl(i, v))));
    }
    let buttons_sec = section("Buttons", button_rows);

    let mut foot: Vec<Element<'static, Message>> = Vec::new();
    if let Some(e) = &d.error {
        foot.push(note(e, true));
    }
    foot.push(
        row![
            primary_pill("Save", man(ManualMsg::Save { show: false })),
            pill("Save and show", man(ManualMsg::Save { show: true })),
            text_action("Cancel", man(ManualMsg::CloseEditor), OFF),
        ]
        .spacing(12)
        .align_y(iced::alignment::Vertical::Center)
        .into(),
    );
    column![
        text(title).size(16).font(SEMIBOLD).color(rgb(INK)),
        identity,
        text_sec,
        images,
        time_sec,
        buttons_sec,
        column(foot).spacing(10),
    ]
    .spacing(22)
    .into()
}

/// The Custom status page: what is on Discord now, the saved statuses, import and rotation.
fn custom_page(ctx: &Ctx) -> Vec<Element<'static, Message>> {
    let s = &ctx.settings;
    let mut page: Vec<Element<'static, Message>> = Vec::new();

    // Now: what is on Discord from here, and when it shows
    let on = s.manual.active.is_some();
    let when_opts = vec![
        Choice { value: CustomWhen::Instead, label: "Instead of what is playing".into() },
        Choice { value: CustomWhen::WhenIdle, label: "Only when nothing is playing".into() },
    ];
    let when_sel = Choice { value: s.custom_when, label: if s.custom_when == CustomWhen::Instead { "Instead of what is playing" } else { "Only when nothing is playing" }.into() };
    let mut now_rows: Vec<Element<'static, Message>> = vec![field("Now", text(ctx.showing.clone()).size(14).color(rgb(INK)).into())];
    if on {
        now_rows.push(field("", pill("Stop", man(ManualMsg::Stop))));
    }
    now_rows.push(field("Show it", pick(when_opts, when_sel, Edit::CustomWhen)));
    page.push(section("Custom status", now_rows));

    // Saved statuses: Show is the main step; Delete is quiet and red so it is not pressed by mistake
    let mut saved: Vec<Element<'static, Message>> = Vec::new();
    if s.manual.presets.is_empty() {
        saved.push(note("No statuses saved yet. Make one with New status, then Show it here.", false));
    }
    for p in &s.manual.presets {
        let live = ctx.manual.as_ref().is_some_and(|c| c.under_text == p.name);
        let mut title = row![text(p.name.clone()).size(14).font(SEMIBOLD).color(rgb(INK))].spacing(8).align_y(iced::alignment::Vertical::Center);
        if live {
            title = title.push(text("On Discord now").size(11).color(rgb(ACCENT)));
        }
        let info = column![title, text(format!("{} {}", p.kind.verb(), p.lines[0])).size(12).color(rgb(OFF))].spacing(3).width(Length::Fill);
        let actions = row![
            primary_pill("Show", man(ManualMsg::Show(p.name.clone()))),
            pill("Edit", man(ManualMsg::EditStatus(p.name.clone()))),
            pill("Copy", man(ManualMsg::Copy(p.name.clone()))),
            text_action("Delete", man(ManualMsg::Delete(p.name.clone())), RED),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center);
        saved.push(rowed(row![info, actions].spacing(12).align_y(iced::alignment::Vertical::Center).into()));
    }
    saved.push(field("", primary_pill("New status", man(ManualMsg::NewStatus))));
    page.push(section("Saved statuses", saved));


    page
}

pub fn view(ctx: Ctx) -> Element<'static, Message> {
    let s = &ctx.settings;
    // a saved status on show replaces the track, so the preview shows that instead
    let custom = ctx.manual.is_some();
    let card = match &ctx.manual {
        Some(c) => Some(c.clone()),
        None => presence::build(&ctx.track, s, &ctx.lookup, &ctx.app, &presence::service("music.apple.com")),
    };

    // The "After the type" options show each line as it would read now, so labels ignore paused state.
    let label_track = Track { paused: false, ..ctx.track.clone() };
    let lines: [String; 3] = presence::build(&label_track, s, &ctx.lookup, &ctx.app, &presence::service("music.apple.com")).map(|c| c.lines).unwrap_or_default();
    let pre = settings::prefixes(s, &ctx.track.artist, &ctx.track.album, Kind::Listening.verb());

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
        "Your status",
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

    // Sources: what may reach Discord. Searchable toggles, grouped by where they play.
    let total = 1 + crate::browser::SITES.len();
    let on_count = usize::from(!s.ignore_desktop) + crate::browser::SITES.iter().filter(|(k, _)| !s.disabled_sites.iter().any(|d| d == *k)).count();
    let desktop: Vec<Element<'static, Message>> = if settings::matches_search("Apple Music app", &ctx.search) {
        vec![source_row("Apple Music app", !s.ignore_desktop, |v| Edit::IgnoreDesktop(!v))]
    } else {
        Vec::new()
    };
    let mut sites: Vec<Element<'static, Message>> = Vec::new();
    for (key, name) in crate::browser::SITES {
        if settings::matches_search(name, &ctx.search) {
            sites.push(source_row(name, !s.disabled_sites.iter().any(|k| k == key), move |v| Edit::Site(key, v)));
        }
    }
    let search = text_input("Search apps and sites", &ctx.search).on_input(Message::SourceSearch).size(14.0).style(text_input_style).width(Length::Fill);
    let mut sources_body: Vec<Element<'static, Message>> = vec![
        text(format!("{on_count} of {total} on")).size(12).color(rgb(OFF)).into(),
        note("A switched-off app or site never reaches Discord. Sites also need to be on in the extension's options.", false),
        search.into(),
    ];
    if desktop.is_empty() && sites.is_empty() {
        sources_body.push(note(&format!("No app or site matches \"{}\".", ctx.search.trim()), false));
    }
    if !desktop.is_empty() {
        sources_body.push(group("Desktop app", desktop));
    }
    if !sites.is_empty() {
        sources_body.push(group("Browser sites", sites));
    }
    let sources = section("Sources", sources_body);

    // The token the browser extension sends with each report. Copy it, or make a new one if it leaked or was lost.
    let token_buttons = row![
        pill("Copy", Message::Prefs(Pref::CopyToken)),
        pill("Make new token", Message::Prefs(Pref::NewToken)),
    ]
    .spacing(8);
    let browser_sec = section(
        "Browser extension",
        vec![
            field("Token", text_input("", &s.browser_token).size(12).style(text_input_style).into()),
            field("", token_buttons.into()),
            note("Paste this into the extension's options page. Making a new token stops the old one.", false),
        ],
    );

    // Song lookup
    let mut store_opts = vec![Choice { value: "auto".to_string(), label: store_label("auto", ctx.region.as_deref()) }];
    store_opts.extend(STOREFRONTS.iter().map(|c| Choice { value: c.to_string(), label: store_label(c, None) }));
    let store_sel = Choice { value: s.store.clone(), label: store_label(&s.store, ctx.region.as_deref()) };
    let lookup_section = section(
        "Song lookup",
        vec![
            field("Store to search", pick(store_opts, store_sel, Edit::Store)),
            note("Covers and Apple Music links come from this store. Some releases are only in their own country's store.", false),
        ],
    );

    // Missing cover
    let ph_opts = vec![
        Choice { value: Placeholder::AppIcon, label: "Show the app icon".into() },
        Choice { value: Placeholder::NoPicture, label: "Show no picture".into() },
    ];
    let ph_sel = Choice { value: s.placeholder, label: if s.placeholder == Placeholder::AppIcon { "Show the app icon" } else { "Show no picture" }.into() };
    let cover_section = section("When no cover is found", vec![field("Picture", pick(ph_opts, ph_sel, Edit::Placeholder))]);

    let page: Vec<Element<'static, Message>> = match ctx.tab {
        Tab::Status => vec![status, detail, paused, links],
        Tab::Custom => custom_page(&ctx),
        Tab::Editor => match &ctx.draft {
            Some(d) => vec![editor(d)],
            None => vec![section("Status editor", vec![note("No status is open. Use New status or Edit in Custom status.", false)])],
        },
        Tab::Sources => vec![sources, browser_sec],
        Tab::Lookup => vec![lookup_section, cover_section],
    };
    let form = scrollable(column(page).spacing(22).padding(20).width(Length::Fill)).width(Length::Fill).height(Length::Fill);
    let form = container(form).width(Length::Fill).height(Length::Fill).style(|_| panel(PAPER, 0.0));

    let mut body = row![sidebar(ctx.tab), form].spacing(0).height(Length::Fill);
    // the preview belongs to the pages that shape a status: "Your status" and "Custom status"
    if matches!(ctx.tab, Tab::Status | Tab::Custom | Tab::Editor) {
        let (card, cover, backdrop) = if matches!(ctx.tab, Tab::Custom | Tab::Editor) {
            // the editor previews its draft, even before it is saved
            let card = match &ctx.draft {
                Some(d) => Some(presence::manual_card(&d.preset, &ctx.app, 0.0, manual::Clock::Off)),
                None => ctx.manual.clone(),
            };
            (card, None, None)
        } else if custom {
            (card, None, None)
        } else {
            (card, ctx.cover, ctx.backdrop)
        };
        body = body.push(preview(card, &ctx.app, cover, &ctx.track, &ctx.who, backdrop));
    }
    body.into()
}


/// The member-list row and profile card, drawn from the same card Discord receives.
/// The background is the playing track's blurred cover under a scrim, or plain plum without one.
fn preview(card: Option<Card>, app: &AppInfo, cover: Option<Handle>, track: &Track, who: &Who, backdrop: Option<(Handle, f32)>) -> Element<'static, Message> {
    let heading = text("What friends see").size(16).font(SEMIBOLD).color(rgb(INK));
    let member_line = match &card {
        Some(c) => format!("{} {}", c.kind().verb(), c.under_text),
        None => "Not sharing right now".to_string(),
    };
    let name = who.me.as_ref().map_or_else(|| "Your name".to_string(), |m| m.name.clone());
    let member = container(
        row![
            avatar_circle(who.avatar.clone(), 28.0),
            column![text(name).size(13).color(rgb(DC_STRONG)), text(member_line).size(11).color(rgb(DC_SUB))].spacing(2),
        ]
        .spacing(10)
        .align_y(iced::alignment::Vertical::Center),
    )
    .padding(10)
    .width(Length::Fill)
    .style(|_| panel(CARD, 8.0));

    let body: Element<'static, Message> = match card {
        None => text("Your status is cleared while paused.").size(12).color(rgb(DC_SUB)).into(),
        Some(c) => profile(&c, app, cover, track),
    };
    let mut col = column![heading, member].spacing(14);
    col = col.push(body);
    let content = container(col.padding(16).width(Length::Fill)).width(Length::Fill).height(Length::Fill);

    let base: Element<'static, Message> = match backdrop {
        Some((handle, scrim)) => stack![
            image(handle).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Cover),
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style { background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, scrim))), ..Default::default() }),
        ]
        .into(),
        None => container(Space::new()).width(Length::Fill).height(Length::Fill).style(|_| panel(PLUM, 0.0)).into(),
    };

    // clip: the software renderer draws a Cover-fit image past its bounds otherwise
    container(stack![base, content]).width(Length::Fixed(300.0)).height(Length::Fill).clip(true).into()
}

/// A round avatar, or a grey circle when there is no picture yet.
fn avatar_circle(handle: Option<Handle>, size: f32) -> Element<'static, Message> {
    match handle {
        Some(h) => image(h).width(size).height(size).border_radius(size / 2.0).into(),
        None => container(Space::new()).width(size).height(size).style(move |_| panel(OFF, size / 2.0)).into(),
    }
}

fn profile(c: &Card, app: &AppInfo, cover: Option<Handle>, track: &Track) -> Element<'static, Message> {
    let art: Element<'static, Message> = match cover {
        Some(h) if c.large_image.is_some() => image(h).width(56).height(56).into(),
        _ => container(Space::new()).width(56).height(56).style(|_| panel(DC_LINE, 6.0)).into(),
    };
    let head = if c.own.is_some() { c.under_text.clone() } else { app.name.clone() };
    let mut lines = column![text(format!("{} {head}", c.kind().verb())).size(11).font(SEMIBOLD).color(rgb(DC_SUB))].spacing(3);
    for (i, l) in c.lines.iter().enumerate().filter(|(_, l)| !l.is_empty()) {
        let (size, color) = if i == 0 { (14, DC_STRONG) } else { (12, DC_SUB) };
        lines = lines.push(text(l.clone()).size(size).color(rgb(color)));
    }
    let mut body = column![row![art, lines].spacing(12)].spacing(10);
    if c.progress_bar && !c.paused && track.duration > 0.0 {
        let ratio = (c.position / c.duration).clamp(0.0, 1.0) as f32;
        body = body.push(progress_bar(0.0..=1.0, ratio).girth(3).style(|_| progress_bar::Style {
            background: Background::Color(rgb(DC_LINE)),
            bar: Background::Color(rgb(DC_STRONG)),
            border: Default::default(),
        }));
    }
    if !c.buttons.is_empty() {
        let mut buttons = column![].spacing(6);
        for (label, _) in &c.buttons {
            buttons = buttons.push(container(text(label.clone()).size(12).color(rgb(DC_STRONG))).padding([6, 10]).width(Length::Fill).style(|_| panel(DC_LINE, 4.0)));
        }
        body = body.push(buttons);
        body = body.push(text("Discord hides buttons on your own profile, but everyone else sees them.").size(10).color(rgb(DC_SUB)));
    }
    container(body).padding(12).width(Length::Fill).style(|_| panel(CARD, 8.0)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_labels_name_the_region_or_the_fallback() {
        assert_eq!(store_label("auto", Some("id")), "Your computer's region (ID)");
        assert_eq!(store_label("auto", None), "Your computer's region (not known, uses US)");
        assert_eq!(store_label("jp", Some("id")), "JP");
    }

    #[test]
    fn family_is_the_bundled_font_name() {
        assert_eq!(crate::ui_main::FAMILY, "Schibsted Grotesk");
    }
}
