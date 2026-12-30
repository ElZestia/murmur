//! Menu-bar / tray icon: the current track, the sharing switch and the window actions.

use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

const SIZE: u32 = 32;

/// What the icon says: the Murmur dots solid while a song shows on Discord, faded while sharing
/// with nothing shown, and faded with a slash while sharing is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Showing,
    Ready,
    Off,
}

pub fn look_for(sharing: bool, showing: bool) -> Look {
    match (sharing, showing) {
        (false, _) => Look::Off,
        (true, true) => Look::Showing,
        (true, false) => Look::Ready,
    }
}

/// The small-size logo cut (design/logo/murmur-symbol-small.svg) on the 32 px icon: x, y, radius.
const DOTS: [(f32, f32, f32); 5] = [(4.5, 16.0, 1.6), (10.25, 20.25, 2.8), (16.0, 16.0, 3.2), (21.75, 11.75, 2.8), (27.5, 16.0, 1.6)];

/// Pixels for one look. On macOS the icon is a template (black, tinted by the menu bar).
pub fn rgba(look: Look) -> Vec<u8> {
    let rgb = if cfg!(target_os = "macos") { [0, 0, 0] } else { [0xC9, 0x7F, 0x2E] };
    let dim: f32 = if look == Look::Showing { 1.0 } else { 0.44 };
    (0..SIZE * SIZE)
        .flat_map(|i| {
            let (x, y) = ((i % SIZE) as f32 + 0.5, (i / SIZE) as f32 + 0.5);
            let dots = DOTS.iter().map(|&(cx, cy, r)| (r - ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() + 0.5).clamp(0.0, 1.0)).fold(0.0, f32::max) * dim;
            let slash = if look == Look::Off { (1.0 - ((x - y).abs() / 2f32.sqrt() - 1.0)).clamp(0.0, 1.0) } else { 0.0 };
            [rgb[0], rgb[1], rgb[2], (dots.max(slash) * 255.0) as u8]
        })
        .collect()
}

pub struct Tray {
    icon: TrayIcon, // must stay alive or the icon disappears
    menu: Menu,
    update_shown: bool,
    pub update: MenuItem, // "Update available", in the menu only while a newer release is known
    look: Look,
    pub now: MenuItem,
    pub share: CheckMenuItem,
    pub show: MenuItem,
    pub settings: MenuItem,
    pub logs: MenuItem,
    pub quit: MenuItem,
}

impl Tray {
    pub fn build() -> Result<Tray, Box<dyn std::error::Error>> {
        // shortcut: tray-icon needs a GTK loop on Linux that iced does not run; closing the window quits instead.
        if cfg!(target_os = "linux") {
            return Err("tray is not supported on Linux yet".into());
        }
        let now = MenuItem::new("Nothing playing", false, None);
        let share = CheckMenuItem::new("Show on Discord", true, true, None);
        let show = MenuItem::new("Open window", true, None);
        let settings = MenuItem::new("Settings…", true, None);
        let logs = MenuItem::new("Show logs", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::new();
        menu.append_items(&[&now, &PredefinedMenuItem::separator(), &share, &show, &settings, &logs, &PredefinedMenuItem::separator(), &quit])?;
        let look = Look::Ready;
        let icon = Icon::from_rgba(rgba(look), SIZE, SIZE)?;
        let builder = TrayIconBuilder::new().with_menu(Box::new(menu.clone())).with_tooltip("Murmur");
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(icon);
        let icon = builder.build()?;
        let update = MenuItem::new("Update available", true, None);
        Ok(Tray { icon, menu, update_shown: false, update, look, now, share, show, settings, logs, quit })
    }

    pub fn set_now(&self, text: &str) {
        self.now.set_text(text);
    }

    pub fn set_sharing(&self, on: bool) {
        self.share.set_checked(on);
    }

    /// Adds or removes the update line and keeps the tooltip in step. The icon itself stays as it is.
    pub fn set_update(&mut self, version: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
        match version {
            Some(v) => {
                self.update.set_text(format!("Update available: {v}"));
                if !self.update_shown {
                    self.menu.insert(&self.update, 1)?; // right under the track line
                    self.update_shown = true;
                }
                self.icon.set_tooltip(Some(format!("Murmur: update {v} available")))?;
            }
            None if self.update_shown => {
                self.menu.remove(&self.update)?;
                self.update_shown = false;
                self.icon.set_tooltip(Some("Murmur"))?;
            }
            None => {}
        }
        Ok(())
    }

    /// Swaps the icon only when the look changes.
    pub fn set_look(&mut self, look: Look) -> Result<(), Box<dyn std::error::Error>> {
        if look != self.look {
            let icon = Some(Icon::from_rgba(rgba(look), SIZE, SIZE)?);
            #[cfg(target_os = "macos")]
            self.icon.set_icon_templated(icon)?;
            #[cfg(not(target_os = "macos"))]
            self.icon.set_icon(icon)?;
            self.look = look;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_follows_sharing_and_what_shows() {
        assert_eq!(look_for(false, true), Look::Off);
        assert_eq!(look_for(true, true), Look::Showing);
        assert_eq!(look_for(true, false), Look::Ready);
    }

    #[test]
    fn each_look_has_its_own_pixels() {
        let (a, b, c) = (rgba(Look::Showing), rgba(Look::Ready), rgba(Look::Off));
        assert_eq!(a.len(), (SIZE * SIZE * 4) as usize);
        assert!(a != b && b != c && a != c);
        // the centre dot is solid only when showing
        let centre = ((SIZE / 2 * SIZE + SIZE / 2) * 4 + 3) as usize;
        assert_eq!((a[centre], b[centre]), (0xFF, 112));
    }
}
