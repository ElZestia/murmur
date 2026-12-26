//! What friends see: the member-list row and profile card, drawn as Discord draws them.

use super::Who;
use super::widgets::panel;
use crate::Message;
use crate::media::color::PLUM;
use crate::presence::manual;
use crate::presence::{AppInfo, Card};
use crate::sources::Track;
use crate::ui::main_window::clock;
use crate::ui::shell::TITLEBAR;
use crate::ui::theme::{INK, OFF, SEMIBOLD, rgb};
use iced::widget::image::Handle;
use iced::widget::{Space, column, container, image, progress_bar, row, stack, text};
use iced::{Background, Color, Element, Length, Padding};

// Discord's own palette, so the preview reads as Discord rather than as this app
const CARD: [u8; 3] = [0x1E, 0x1F, 0x22];
const DC_LINE: [u8; 3] = [0x4E, 0x50, 0x58];
const DC_SUB: [u8; 3] = [0xB5, 0xBA, 0xC1];
const DC_STRONG: [u8; 3] = [0xF2, 0xF3, 0xF5];

/// The member-list row and profile card, drawn from the same card Discord receives.
/// The background is the playing track's blurred cover under a scrim, or plain plum without one.
pub fn preview(card: Option<Card>, app: &AppInfo, cover: Option<Handle>, track: &Track, who: &Who, backdrop: Option<(Handle, f32)>) -> Element<'static, Message> {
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
    let content = container(col.padding(16).width(Length::Fill)).padding(Padding::default().top(TITLEBAR)).width(Length::Fill).height(Length::Fill);

    let base: Element<'static, Message> = match backdrop {
        Some((handle, scrim)) => stack![
            // stretched, not Cover: the software renderer draws a Cover-fit image past its bounds, over the form,
            // and a blur looks the same either way
            image(handle).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Fill),
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style { background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, scrim))), ..Default::default() }),
        ]
        .into(),
        None => container(Space::new()).width(Length::Fill).height(Length::Fill).style(|_| panel(PLUM, 0.0)).into(),
    };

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
    let head = match &c.extras {
        Some(extras) => extras.title.clone().unwrap_or_else(|| c.under_text.clone()),
        None => app.name.clone(),
    };
    let mut lines = column![text(format!("{} {head}", c.kind().verb())).size(11).font(SEMIBOLD).color(rgb(DC_SUB))].spacing(3);
    for (i, l) in c.lines.iter().enumerate().filter(|(_, l)| !l.is_empty()) {
        let (size, color) = if i == 0 { (14, DC_STRONG) } else { (12, DC_SUB) };
        lines = lines.push(text(l.clone()).size(size).color(rgb(color)));
    }
    if let Some(manual::Clock::From(ms)) = c.extras.as_ref().map(|extras| extras.clock) {
        lines = lines.push(text(clock((manual::now_ms() - ms) as f64 / 1000.0)).size(12).color(rgb(DC_SUB)));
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
