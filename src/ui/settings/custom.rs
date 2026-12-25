//! The Custom status page and the status editor.

use super::Ctx;
use super::widgets::{Choice, field, note, pick, pill, primary_pill, rowed, section};
use crate::Message;
use crate::presence::manual::{Draft, Field, Kind, Timing};
use crate::settings::prefs::{ManualMsg, Msg as Pref};
use crate::settings::{CustomWhen, Edit};
use crate::ui::theme::{ACCENT, INK, OFF, RED, SEMIBOLD, menu_style, pick_style, rgb, text_input_style};
use iced::widget::{button, column, pick_list, row, text, text_input};
use iced::{Border, Element, Length};

/// A message for the custom status page.
fn man(m: ManualMsg) -> Message {
    Message::Prefs(Pref::Manual(m))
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

/// A pick list that sends a message instead of a setting.
fn pick_msg<T: Clone + PartialEq + 'static>(options: Vec<Choice<T>>, selected: Option<Choice<T>>, on: impl Fn(T) -> Message + 'static) -> Element<'static, Message> {
    pick_list(options, selected, move |c: Choice<T>| on(c.value)).width(Length::Fixed(270.0)).text_size(14.0).style(pick_style).menu_style(menu_style).into()
}

/// A text box in the status editor that sends each change.
fn draft_input(placeholder: &str, value: &str, on: impl Fn(String) -> Field + 'static) -> Element<'static, Message> {
    text_input(placeholder, value).on_input(move |v| man(ManualMsg::Field(on(v)))).width(Length::Fixed(270.0)).size(14.0).style(text_input_style).into()
}

/// The status editor, in sections: identity, text, images, time and buttons. The save actions sit at the foot.
pub fn editor(d: &Draft) -> Element<'static, Message> {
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
pub fn page(ctx: &Ctx) -> Vec<Element<'static, Message>> {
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
