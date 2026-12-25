//! Main window: the current track over its blurred cover, the sharing state and the Show on Discord switch.

use crate::color::PLUM;
use crate::source::Track;
use crate::shell;
use crate::Message;
use iced::alignment::{Horizontal, Vertical};
use iced::font::{Family, Weight};
use iced::widget::image::Handle;
use iced::widget::{button, column, container, image, progress_bar, responsive, row, stack, text, toggler, Space};
use iced::{Background, Border, Color, ContentFit, Element, Font, Length, Padding, Shadow, Size, Vector};

// Bundled Schibsted Grotesk (SIL OFL 1.1, see assets/fonts/OFL.txt).
pub const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/SchibstedGrotesk-Regular.ttf");
pub const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/SchibstedGrotesk-SemiBold.ttf");
pub const FAMILY: &str = "Schibsted Grotesk";
pub const SEMIBOLD: Font = Font { family: Family::Name(FAMILY), weight: Weight::Semibold, ..Font::DEFAULT };

pub const INK: [u8; 3] = [0xF4, 0xF1, 0xEC];
pub const SOFT: [u8; 3] = crate::color::SOFT;
pub const OFF: [u8; 3] = crate::color::OFF;
pub const RED: [u8; 3] = [0xFF, 0x8A, 0x7E]; // Discord isn't open
pub const ACCENT: [u8; 3] = [0xED, 0xB9, 0x80]; // the one lit thing: sharing on, focus, selection
pub const ACCENT_INK: [u8; 3] = [0x20, 0x13, 0x07];
pub const PAPER: [u8; 3] = [0x14, 0x10, 0x12];
pub const PAPER2: [u8; 3] = [0x1D, 0x19, 0x1B];
pub const PAPER3: [u8; 3] = [0x26, 0x20, 0x1F];
pub const RULE: [u8; 3] = [0x2C, 0x28, 0x2A];

const PAD: f32 = 16.0;
/// The card stops widening here, so a large window doesn't stretch the cover and the progress bar.
const MAX_W: f32 = 480.0;
/// The height everything but the cover needs: title, artist, progress, status, switch row and gaps.
const RESERVED_H: f32 = 256.0;
const MIN_COVER: f32 = 96.0;

pub fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgb8(c[0], c[1], c[2])
}

/// Which sentence and dot the status line shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Hidden,
    NotOpen,
    Nothing,
    Cleared,
    Showing,
}

/// Headline, detail and kind for the sharing state. `friends_see` is what Discord shows, such as
/// "Listening to ...", or `None` when the status is cleared.
pub fn status(sharing: bool, playing: Option<&Track>, discord_down: bool, friends_see: Option<&str>) -> (Kind, String, String) {
    if !sharing {
        return (Kind::Hidden, "Hidden from Discord".into(), String::new());
    }
    if discord_down {
        return (Kind::NotOpen, "Discord isn't open".into(), "Open it and this reconnects on its own.".into());
    }
    let Some(track) = playing else {
        return (Kind::Nothing, "Nothing is playing".into(), "Play something and it shows here and on Discord.".into());
    };
    match friends_see {
        None => (Kind::Cleared, "Paused, so your status is clear.".into(), String::new()),
        Some(text) => {
            let headline = if track.paused { "Paused, still showing on Discord" } else { "Showing on Discord" };
            (Kind::Showing, headline.into(), format!("Friends see \"{text}\""))
        }
    }
}

/// Shortens a title to about two lines of `per_line` characters, ending with "…".
/// shortcut: counts characters, not measured width; iced has no ellipsis or line clamp.
pub fn clip(s: &str, per_line: usize) -> String {
    let limit = per_line * 2;
    if s.chars().count() <= limit {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(limit - 1).collect::<String>())
    }
}

/// m:ss for a position in seconds.
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The side of the square cover for a window of this size: as wide as the card allows, but never so tall
/// that the text and switch below it are pushed out of the window. `extra` is the height of wrapped text lines.
pub fn cover_side(size: Size, extra: f32) -> f32 {
    (size.width - 2.0 * PAD).min(MAX_W).min(size.height - RESERVED_H - extra).max(MIN_COVER)
}

/// The blurred cover behind the window. While a new one arrives, `from` fades out under `to`:
/// `t` goes 0 to 1 over the fade. `scrim` is the black layer laid over both.
#[derive(Clone)]
pub struct Backdrop {
    pub from: Option<Handle>,
    pub to: Option<Handle>,
    pub t: f32,
    pub scrim: f32,
}

/// Everything the main window draws, owned so the view needs no borrows.
#[derive(Clone)]
pub struct MainView {
    pub track: Option<Track>, // position already advanced to now, or a Dota 2 match standing in for a track
    pub match_clock: Option<String>, // set for a match, which has a clock instead of a progress bar
    pub cover: Option<Handle>,
    pub backdrop: Backdrop,
    pub sharing: bool,
    pub status: (Kind, String, String),
}

fn panel(fill: Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    }
}

/// Text with a 1px dark copy behind it, so it reads on bright covers. iced has no text shadow, so two copies are stacked.
fn label(s: String, size: f32, color: [u8; 3], font: Font) -> Element<'static, Message> {
    let shadow = container(text(s.clone()).size(size).font(font).color(Color::from_rgba(0.0, 0.0, 0.0, 0.6)))
        .padding(Padding { top: 1.0, left: 1.0, right: 0.0, bottom: 0.0 });
    stack![shadow, text(s).size(size).font(font).color(rgb(color))].into()
}

fn full(e: impl Into<Element<'static, Message>>) -> Element<'static, Message> {
    container(e).width(Length::Fill).height(Length::Fill).into()
}

/// The status dot: amber while the song shows on Discord, red when Discord isn't open, none otherwise.
fn dot(kind: Kind) -> Element<'static, Message> {
    let fill = match kind {
        Kind::Showing => Some(ACCENT),
        Kind::NotOpen => Some(RED),
        _ => None,
    };
    container(Space::new().width(8.0).height(8.0))
        .style(move |_| container::Style {
            background: fill.map(|c| Background::Color(rgb(c))),
            border: Border { radius: 4.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// The logo's six dots (design/logo/murmur-symbol.svg) at rest, built from containers so no asset is needed.
fn mark() -> Element<'static, Message> {
    // centre x, centre y and radius on the logo's 256 grid
    const DOTS: [(f32, f32, f32); 6] = [(32.0, 128.0, 8.0), (70.4, 166.0, 15.1), (108.8, 151.5, 19.4), (147.2, 104.5, 19.4), (185.6, 90.0, 15.1), (224.0, 128.0, 8.0)];
    const S: f32 = 0.46; // about 96 px wide
    let (x0, y0, y1) = (24.0, 74.9, 181.1); // the wave's left, top and bottom edges on that grid
    let mut m = row![];
    let mut right = x0 * S;
    for (cx, cy, r) in DOTS {
        let d = 2.0 * r * S;
        let left = (cx - r) * S;
        // the two middle dots touch in the logo, so a gap is never negative
        m = m.push(Space::new().width((left - right).max(0.0)));
        m = m.push(column![
            Space::new().height(((cy - r - y0) * S).max(0.0)),
            container(Space::new().width(d).height(d)).style(move |_| panel(rgb(ACCENT), d / 2.0)),
            Space::new().height(((y1 - cy - r) * S).max(0.0)),
        ]);
        right = left + d;
    }
    m.into()
}

/// The idle middle: the logo at rest, then what is (not) happening, centred.
fn idle(headline: String, detail: String) -> Element<'static, Message> {
    column![mark(), label(headline, 16.0, INK, SEMIBOLD), label(detail, 12.0, SOFT, Font::DEFAULT)]
        .spacing(14.0)
        .align_x(Horizontal::Center)
        .into()
}

/// The sleeve: the cover as large as the window allows, the song under it, the sharing state at the foot.
fn card(v: &MainView, size: Size) -> Element<'static, Message> {
    let width = (size.width - 2.0 * PAD).min(MAX_W);
    // the title scales with the card (about 17pt at the default width), so a wide window doesn't blow it up
    let title_pt = (width * 0.052).clamp(14.0, 20.0);
    let (kind, headline, detail) = v.status.clone();
    let mut col = column![].spacing(16.0).width(Length::Fixed(width)).height(Length::Fill);
    // characters that fit on a line; bold capitals are about 0.65 em
    // shortcut: a character-count estimate, not measured text; upgrade if iced gains a measure or line clamp
    let per_line = |font: f32| ((width / (0.65 * font)).max(12.0)) as usize;
    // a wrapped title or status line sits below the cover too, so the cover gives up its height (iced line height is 1.3 em)
    // shortcut: wrap counted by characters, runs high so the cover only shrinks; upgrade with the measure above
    let extra = v.track.as_ref().map_or(0.0, |t| {
        let title_lines = t.title.chars().count().div_ceil(per_line(title_pt)).clamp(1, 2);
        let detail_lines = detail.chars().count().div_ceil(per_line(12.0)).max(1);
        (title_lines - 1) as f32 * 1.3 * title_pt + (detail_lines - 1) as f32 * 1.3 * 12.0
    });

    if let Some(t) = &v.track {
        let side = cover_side(size, extra);
        // the cover lifts off the backdrop with a soft shadow; a paused cover dims a little, as in the prototype
        let paused = t.paused;
        let dim: f32 = if paused { 0.92 } else { 1.0 };
        let cover: Element<'static, Message> = match &v.cover {
            // Cover fills the square; the default Contain letterboxed 4:3 and 16:9 art and showed bands
            Some(h) => container(image(h.clone()).width(side).height(side).content_fit(ContentFit::Cover).border_radius(10.0).opacity(dim))
                .style(|_| container::Style {
                    border: Border { radius: 10.0.into(), ..Default::default() },
                    shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.45), offset: Vector::new(0.0, 14.0), blur_radius: 30.0 },
                    ..Default::default()
                })
                .into(),
            // a match whose picture is still loading: the logo keeps the square from looking broken
            None if v.match_clock.is_some() => container(mark()).center_x(side).center_y(side).style(|_| panel(rgb(PAPER3), 10.0)).into(),
            None => container(Space::new()).width(side).height(side).style(|_| panel(rgb(PAPER3), 10.0)).into(),
        };
        col = col.push(cover);
        col = col.push(
            column![
                label(clip(&t.title, per_line(title_pt)), title_pt, INK, SEMIBOLD),
                label(clip(&t.artist, per_line(15.0) / 2), 15.0, SOFT, Font::DEFAULT),
                label(clip(&t.album, per_line(12.0) / 2), 12.0, SOFT, Font::DEFAULT),
            ]
            .spacing(2.0),
        );
        let ratio = if t.duration > 0.0 { (t.position / t.duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let progress: Element<'static, Message> = match &v.match_clock {
            Some(clock) => label(clock.clone(), 12.0, SOFT, Font::DEFAULT),
            None => column![
                progress_bar(0.0..=1.0, ratio).girth(4).style(move |_| progress_bar::Style {
                    background: Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.22)),
                    bar: Background::Color(rgb(if paused { SOFT } else { INK })),
                    border: Border { radius: 2.0.into(), ..Default::default() },
                }),
                row![label(clock(t.position), 12.0, SOFT, Font::DEFAULT), Space::new().width(Length::Fill), label(clock(t.duration), 12.0, SOFT, Font::DEFAULT)],
            ]
            .spacing(4.0)
            .into(),
        };
        col = col.push(progress);
    }

    // foot: a hairline, then Settings and the sharing switch; the state sits above them, or in the middle when nothing plays
    let hairline = container(Space::new().height(1.0)).width(Length::Fill).style(|_| panel(Color::from_rgba(1.0, 1.0, 1.0, 0.14), 0.0));
    let settings = button(label("Settings…".into(), 13.0, SOFT, Font::DEFAULT))
        .on_press(Message::Shell(shell::Msg::OpenSettings))
        .padding([6.0, 2.0])
        .style(|_, status| button::Style { text_color: rgb(if status == button::Status::Hovered { INK } else { SOFT }), ..Default::default() });
    let switch = row![label("Show on Discord".into(), 14.0, INK, Font::DEFAULT), toggler(v.sharing).on_toggle(Message::Sharing).style(crate::style::toggler_style)]
        .spacing(12.0)
        .align_y(Vertical::Center);
    let controls = row![settings, Space::new().width(Length::Fill), switch].align_y(Vertical::Center);
    if v.track.is_some() {
        let state = row![
            container(dot(kind)).padding(Padding { top: 7.0, ..Default::default() }),
            column![label(headline, 14.0, INK, Font::DEFAULT), label(detail, 12.0, SOFT, Font::DEFAULT)].spacing(2.0),
        ]
        .spacing(12.0);
        col = col.push(column![hairline, state, controls].spacing(12.0));
    } else {
        // nothing playing: the logo and the state take the middle, so the controls aren't left alone at the top
        col = col.push(container(idle(headline, detail)).width(Length::Fill).height(Length::Fill).center_x(Length::Fill).center_y(Length::Fill));
        col = col.push(column![hairline, controls].spacing(12.0));
    }

    // padding lives here, not on the outer container, so `size` is the window's real size that cover_side expects
    container(col).padding(PAD).width(Length::Fill).height(Length::Fill).center_x(Length::Fill).into()
}

pub fn view(v: MainView) -> Element<'static, Message> {
    let bd = v.backdrop.clone();
    let base: Element<'static, Message> = match bd.from {
        Some(h) => full(image(h).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover)),
        None => full(container(Space::new()).style(|_| panel(rgb(PLUM), 0.0)).width(Length::Fill).height(Length::Fill)),
    };
    // a plain fade when there is no cover: the colour's alpha follows the fade
    let top: Element<'static, Message> = match bd.to {
        Some(h) => full(image(h).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover).opacity(bd.t)),
        None => full(container(Space::new()).style(move |_| panel(Color { a: bd.t, ..rgb(PLUM) }, 0.0)).width(Length::Fill).height(Length::Fill)),
    };
    let scrim = full(container(Space::new()).style(move |_| panel(Color::from_rgba(0.0, 0.0, 0.0, bd.scrim), 0.0)).width(Length::Fill).height(Length::Fill));
    let content = container(responsive(move |size| card(&v, size))).width(Length::Fill).height(Length::Fill);

    stack![base, top, scrim, content].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(paused: bool) -> Track {
        Track { title: "Getting Older".into(), artist: "Billie Eilish".into(), album: "Happier Than Ever".into(), duration: 244.0, position: 134.0, paused }
    }

    #[test]
    fn status_covers_every_state() {
        let playing = song(false);
        assert_eq!(status(false, Some(&playing), false, Some("x")).0, Kind::Hidden);
        assert_eq!(status(true, Some(&playing), true, Some("x")).0, Kind::NotOpen);
        assert_eq!(status(true, None, false, None).0, Kind::Nothing);
        assert_eq!(status(true, Some(&song(true)), false, None).0, Kind::Cleared);
        let (kind, head, detail) = status(true, Some(&playing), false, Some("Listening to Billie Eilish"));
        assert_eq!((kind, head.as_str()), (Kind::Showing, "Showing on Discord"));
        assert_eq!(detail, "Friends see \"Listening to Billie Eilish\"");
        assert_eq!(status(true, Some(&song(true)), false, Some("x")).1, "Paused, still showing on Discord");
    }

    #[test]
    fn clip_keeps_short_titles_and_cuts_long_ones_with_an_ellipsis() {
        assert_eq!(clip("Getting Older", 26), "Getting Older");
        let long = "a".repeat(80);
        let cut = clip(&long, 26);
        assert_eq!(cut.chars().count(), 52);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn clock_is_minutes_and_padded_seconds() {
        assert_eq!(clock(134.0), "2:14");
        assert_eq!(clock(244.0), "4:04");
        assert_eq!(clock(-3.0), "0:00");
    }

    #[test]
    fn cover_fills_the_card_but_leaves_room_for_the_text() {
        assert_eq!(cover_side(Size::new(360.0, 620.0), 0.0), 328.0, "the design size: as wide as the card");
        assert_eq!(cover_side(Size::new(360.0, 450.0), 0.0), 194.0, "a short window shrinks the cover");
        assert_eq!(cover_side(Size::new(320.0, 300.0), 0.0), 96.0, "never below the minimum");
        assert_eq!(cover_side(Size::new(2000.0, 2000.0), 0.0), MAX_W, "capped on a large window");
        assert_eq!(cover_side(Size::new(360.0, 600.0), 40.0), 304.0, "wrapped text lines shrink the cover");
        assert_eq!(cover_side(Size::new(360.0, 660.0), 53.0), 328.0, "the default window keeps the cover full width with a 2-line title and 3-line detail");
    }
}
