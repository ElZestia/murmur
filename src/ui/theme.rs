//! The night look: fonts, palette and widget styles. Ribbon's two-in-the-morning colours, one amber accent.

use iced::font::{Family, Weight};
use iced::widget::overlay::menu;
use iced::widget::{checkbox, pick_list, text_input, toggler};
use iced::{Background, Border, Color, Font, Shadow, Theme};

// Bundled Schibsted Grotesk (SIL OFL 1.1, see assets/fonts/OFL.txt).
pub const FONT_REGULAR: &[u8] = include_bytes!("../../assets/fonts/SchibstedGrotesk-Regular.ttf");
pub const FONT_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/SchibstedGrotesk-SemiBold.ttf");
pub const FAMILY: &str = "Schibsted Grotesk";
pub const SEMIBOLD: Font = Font { family: Family::Name(FAMILY), weight: Weight::Semibold, ..Font::DEFAULT };

pub const INK: [u8; 3] = [0xF4, 0xF1, 0xEC];
pub const SOFT: [u8; 3] = crate::media::color::SOFT;
pub const OFF: [u8; 3] = crate::media::color::OFF;
pub const RED: [u8; 3] = [0xFF, 0x8A, 0x7E]; // Discord isn't open
pub const ACCENT: [u8; 3] = [0xED, 0xB9, 0x80]; // the one lit thing: sharing on, focus, selection
pub const ACCENT_INK: [u8; 3] = [0x20, 0x13, 0x07];
pub const PAPER: [u8; 3] = [0x14, 0x10, 0x12];
pub const PAPER2: [u8; 3] = [0x1D, 0x19, 0x1B];
pub const PAPER3: [u8; 3] = [0x26, 0x20, 0x1F];
pub const RULE: [u8; 3] = [0x2C, 0x28, 0x2A];

pub fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgb8(c[0], c[1], c[2])
}

/// A control's 1px outline: brighter when hovered, amber when it has focus.
fn outline(color: [u8; 3]) -> Border {
    Border { radius: 10.0.into(), width: 1.0, color: rgb(color) }
}

pub fn text_input_style(_: &Theme, status: text_input::Status) -> text_input::Style {
    let line = match status {
        text_input::Status::Focused { .. } => ACCENT,
        text_input::Status::Hovered => OFF,
        _ => RULE,
    };
    text_input::Style {
        background: Background::Color(rgb(PAPER2)),
        border: outline(line),
        icon: rgb(OFF),
        placeholder: rgb(OFF),
        value: rgb(INK),
        selection: Color { a: 0.35, ..rgb(ACCENT) },
    }
}

pub fn pick_style(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    let line = match status {
        pick_list::Status::Active => RULE,
        pick_list::Status::Hovered => OFF,
        pick_list::Status::Opened { .. } => ACCENT,
    };
    pick_list::Style { text_color: rgb(INK), placeholder_color: rgb(OFF), handle_color: rgb(OFF), background: Background::Color(rgb(PAPER2)), border: outline(line) }
}

pub fn menu_style(_: &Theme) -> menu::Style {
    menu::Style {
        background: Background::Color(rgb(PAPER3)),
        border: outline(RULE),
        text_color: rgb(INK),
        selected_text_color: rgb(ACCENT_INK),
        selected_background: Background::Color(rgb(ACCENT)),
        shadow: Shadow::default(),
    }
}

pub fn checkbox_style(_: &Theme, status: checkbox::Status) -> checkbox::Style {
    let (checked, enabled) = match status {
        checkbox::Status::Active { is_checked } | checkbox::Status::Hovered { is_checked } => (is_checked, true),
        checkbox::Status::Disabled { is_checked } => (is_checked, false),
    };
    let fade = if enabled { 1.0 } else { 0.5 };
    let fill = if checked { ACCENT } else { PAPER2 };
    let line = if checked { ACCENT } else { OFF };
    checkbox::Style {
        background: Background::Color(Color { a: fade, ..rgb(fill) }),
        icon_color: rgb(ACCENT_INK),
        border: Border { radius: 6.0.into(), width: 1.0, color: Color { a: fade, ..rgb(line) } },
        text_color: Some(if enabled { rgb(INK) } else { rgb(OFF) }),
    }
}

pub fn toggler_style(_: &Theme, status: toggler::Status) -> toggler::Style {
    let on = match status {
        toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } | toggler::Status::Disabled { is_toggled } => is_toggled,
    };
    toggler::Style {
        background: Background::Color(if on { rgb(ACCENT) } else { Color::from_rgba(0.0, 0.0, 0.0, 0.35) }),
        background_border_width: 1.0,
        background_border_color: if on { rgb(ACCENT) } else { Color::from_rgba(1.0, 1.0, 1.0, 0.2) },
        foreground: Background::Color(rgb(if on { ACCENT_INK } else { INK })),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(rgb(INK)),
        border_radius: None,
        padding_ratio: 0.2,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn family_is_the_bundled_font_name() {
        assert_eq!(super::FAMILY, "Schibsted Grotesk");
    }
}
