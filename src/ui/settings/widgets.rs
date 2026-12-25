//! The building blocks every Settings page is made of, including the sources' own pages.

use super::Tab;
use crate::Message;
use crate::settings::Edit;
use crate::settings::prefs::Msg as Pref;
use crate::ui::theme::{ACCENT, ACCENT_INK, INK, OFF, PAPER3, RED, RULE, SEMIBOLD, checkbox_style, menu_style, pick_style, rgb, toggler_style};
use iced::widget::{Space, button, checkbox, column, container, pick_list, row, text, toggler};
use iced::{Background, Border, Element, Length};

pub const OVERRIDE_LABEL: &str = "Use separate settings for this source";
pub const OVERRIDE_HELP: &str = "Changes here affect only this source.";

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

pub fn panel(fill: [u8; 3], radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(rgb(fill))),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn pick<T: Clone + PartialEq + 'static>(options: Vec<Choice<T>>, selected: Choice<T>, on: impl Fn(T) -> Edit + 'static) -> Element<'static, Message> {
    pick_list(options, Some(selected), move |c: Choice<T>| Message::Prefs(Pref::Edit(on(c.value)))).width(Length::Fixed(270.0)).text_size(14.0).style(pick_style).menu_style(menu_style).into()
}

pub fn check(label: &str, on: bool, enabled: bool, edit: fn(bool) -> Edit) -> Element<'static, Message> {
    rowed(checkbox(on).label(label.to_string()).text_size(14.0).style(checkbox_style).on_toggle_maybe(enabled.then_some(move |v| Message::Prefs(Pref::Edit(edit(v))))).into())
}

pub fn note(s: &str, error: bool) -> Element<'static, Message> {
    container(text(s.to_string()).size(12).color(rgb(if error { RED } else { OFF }))).padding([4, 0]).into()
}

/// A setting on its own hairline, like each row of the prototype.
pub fn rowed(e: Element<'static, Message>) -> Element<'static, Message> {
    let hairline = container(Space::new().height(1.0)).width(Length::Fill).style(|_| panel(RULE, 0.0));
    column![hairline, container(e).padding([8, 0])].into()
}

pub fn field(label: &str, control: Element<'static, Message>) -> Element<'static, Message> {
    rowed(row![text(label.to_string()).size(13).color(rgb(OFF)).width(Length::Fixed(130.0)), control].spacing(10).align_y(iced::alignment::Vertical::Center).into())
}

pub fn section(title: &str, body: Vec<Element<'static, Message>>) -> Element<'static, Message> {
    column![text(title.to_string()).size(16).font(SEMIBOLD).color(rgb(INK)), column(body)].spacing(8).into()
}

/// A quiet pill button for an action inside a setting.
pub fn pill(label: &str, on_press: Message) -> Element<'static, Message> {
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

/// A toggle on its own row.
pub fn source_row(label: &str, on: bool, edit: impl Fn(bool) -> Edit + 'static) -> Element<'static, Message> {
    rowed(toggler(on).label(label.to_string()).text_size(14.0).style(toggler_style).on_toggle(move |v| Message::Prefs(Pref::Edit(edit(v)))).into())
}

/// The way back from a source's own page.
pub fn back_to_sources() -> Element<'static, Message> {
    // no side padding, so the words line up with the page below
    button(text("Back to Sources").size(12))
        .on_press(Message::Tab(Tab::Sources))
        .padding([6, 0])
        .style(|_, status| button::Style { background: None, text_color: rgb(if status == button::Status::Hovered { INK } else { OFF }), ..Default::default() })
        .into()
}

/// The main step of a group: a filled pill in the amber accent.
pub fn primary_pill(label: &str, on_press: Message) -> Element<'static, Message> {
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
