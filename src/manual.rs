//! Custom statuses the user writes: saved, shown on their own or rotated, and shared as text.

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// Most statuses a user can save.
pub const MAX_PRESETS: usize = 50;
const MAX_NAME: usize = 64;
const MAX_TEXT: usize = 128;
const MAX_LABEL: usize = 32;
const MAX_IMAGE: usize = 256;
const MAX_URL: usize = 512;
const SHARED_FORMAT: &str = "now-playing-presence/status";
const SHARED_VERSION: u32 = 1;

/// The type of activity: Discord writes its word before the title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Kind {
    Playing,
    #[default]
    Listening,
    Watching,
    Competing,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Playing, Kind::Listening, Kind::Watching, Kind::Competing];

    /// The word Discord writes before the title for this type.
    pub fn verb(self) -> &'static str {
        match self {
            Kind::Playing => "Playing",
            Kind::Listening => "Listening to",
            Kind::Watching => "Watching",
            Kind::Competing => "Competing in",
        }
    }
}

/// The time a status shows on Discord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Timing {
    #[default]
    Off,
    SinceShown, // counts from when it was turned on
    Since,      // counts up from a set time
    Until,      // counts down to a set time
}

impl Timing {
    pub const ALL: [Timing; 4] = [Timing::Off, Timing::SinceShown, Timing::Since, Timing::Until];

    pub fn label(self) -> &'static str {
        match self {
            Timing::Off => "No time",
            Timing::SinceShown => "Since I turned it on",
            Timing::Since => "Since a set time",
            Timing::Until => "Counting down to a set time",
        }
    }
}

/// The clock sent to Discord, in unix milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clock {
    Off,
    From(i64),  // the count starts here
    Until(i64), // the countdown ends here
}

/// A time typed as "2026-12-20 20:30", read on this computer's clock. None when it is not that form.
pub fn moment_ms(text: &str) -> Option<i64> {
    let naive = chrono::NaiveDateTime::parse_from_str(text.trim(), "%Y-%m-%d %H:%M").ok()?;
    Some(naive.and_local_timezone(chrono::Local).single()?.timestamp_millis())
}

/// A button on the status: Discord shows up to two.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Button {
    pub label: String,
    pub url: String,
}

/// One saved status, as the user wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ManualPreset {
    pub name: String,        // the title in the list; also its identifier
    pub app_id: String,      // the Discord application that shows it; its name is the title on Discord
    pub kind: Kind,
    pub lines: [String; 2],  // the first and second line
    pub large_image: String, // an https address or an asset name
    pub large_text: String,
    pub small_image: String,
    pub small_text: String,
    pub buttons: [Button; 2],
    pub timing: Timing,
    pub moment: String, // a set time, as "2026-12-20 20:30" on this computer's clock
}

/// The saved statuses and what is showing from them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manual {
    pub presets: Vec<ManualPreset>,
    pub active: Option<String>,   // shown on its own
    pub shown_ms: i64,            // when `active` was turned on, unix ms; restarted at launch
}

impl Manual {
    pub fn find(&self, name: &str) -> Option<&ManualPreset> {
        self.presets.iter().find(|p| p.name == name)
    }

    /// The status on show now and when it began (unix ms), or `None` when nothing custom shows.
    pub fn current(&self) -> Option<(&ManualPreset, i64)> {
        let name = self.active.as_deref()?;
        self.find(name).map(|p| (p, self.shown_ms))
    }

    /// What the custom status is doing now, in plain words.
    pub fn describe(&self) -> String {
        match self.current() {
            Some((p, _)) => format!("Showing \"{}\"", p.name),
            None => "Nothing custom is showing.".into(),
        }
    }

    /// Shows one saved status on its own.
    pub fn show(&mut self, name: &str, now: i64) {
        self.active = Some(name.to_owned());
        self.shown_ms = now;
    }

    /// Stops the custom status.
    pub fn stop(&mut self) {
        self.active = None;
    }

    /// Saves a status, replacing the one with its name. `original` is the name it was opened as, so a rename replaces that one.
    pub fn save(&mut self, preset: ManualPreset, original: Option<&str>) -> Result<(), String> {
        let name = preset.name.clone();
        if original.is_none() && self.find(&name).is_none() && self.presets.len() >= MAX_PRESETS {
            return Err(format!("You can save up to {MAX_PRESETS} statuses. Delete one first."));
        }
        if let Some(old) = original.filter(|o| *o != name) {
            self.presets.retain(|p| p.name != old);
            self.rename_references(old, &name);
        }
        match self.presets.iter_mut().find(|p| p.name == name) {
            Some(slot) => *slot = preset,
            None => self.presets.push(preset),
        }
        Ok(())
    }

    /// Deletes a status; if it was showing, it stops.
    pub fn delete(&mut self, name: &str) {
        self.presets.retain(|p| p.name != name);
        if self.active.as_deref() == Some(name) {
            self.active = None;
        }
    }

    /// At launch the clock restarts: a status counts from when the app opened.
    pub fn restart_clock(&mut self, now: i64) {
        if self.active.is_some() {
            self.shown_ms = now;
        }
    }

    fn rename_references(&mut self, old: &str, new: &str) {
        if self.active.as_deref() == Some(old) {
            self.active = Some(new.to_owned());
        }
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn image_ok(image: &str) -> bool {
    image.is_empty()
        || (image.starts_with("https://") && image.len() <= MAX_IMAGE)
        || (image.len() <= 32 && image.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

fn button_ok(b: &Button) -> bool {
    (1..=MAX_LABEL).contains(&b.label.chars().count()) && b.url.starts_with("https://") && b.url.len() <= MAX_URL
}

impl ManualPreset {
    /// The clock to show, given when the status was turned on (unix ms) and the time now.
    pub fn clock(&self, shown_ms: i64, now: i64) -> Clock {
        match self.timing {
            Timing::Off => Clock::Off,
            Timing::SinceShown => Clock::From(shown_ms),
            Timing::Since => moment_ms(&self.moment).map_or(Clock::Off, Clock::From),
            Timing::Until => match moment_ms(&self.moment) {
                Some(end) if end > now => Clock::Until(end),
                _ => Clock::Off,
            },
        }
    }

    /// Trims the text, checks every field and returns the status ready to save.
    pub fn validated(mut self) -> Result<Self, String> {
        self.name = self.name.trim().to_owned();
        if self.name.is_empty() || self.name.chars().count() > MAX_NAME {
            return Err(format!("The name needs 1 to {MAX_NAME} characters."));
        }
        self.app_id = self.app_id.trim().to_owned();
        let id_ok = (17..=20).contains(&self.app_id.len()) && self.app_id.bytes().all(|b| b.is_ascii_digit());
        if !id_ok {
            return Err("The application id is the number Discord shows for the application.".into());
        }
        for line in self.lines.iter_mut() {
            *line = line.trim().to_owned();
            if line.chars().count() > MAX_TEXT {
                return Err(format!("Each line can have up to {MAX_TEXT} characters."));
            }
        }
        self.large_text = self.large_text.trim().to_owned();
        self.small_text = self.small_text.trim().to_owned();
        if self.large_text.chars().count() > MAX_TEXT || self.small_text.chars().count() > MAX_TEXT {
            return Err(format!("Image text can have up to {MAX_TEXT} characters."));
        }
        self.large_image = self.large_image.trim().to_owned();
        self.small_image = self.small_image.trim().to_owned();
        if !image_ok(&self.large_image) || !image_ok(&self.small_image) {
            return Err("An image is an https address or an asset name of letters, digits, _ or -.".into());
        }
        for b in self.buttons.iter_mut() {
            b.label = b.label.trim().to_owned();
            b.url = b.url.trim().to_owned();
        }
        if self.buttons.iter().any(|b| !(b.label.is_empty() && b.url.is_empty()) && !button_ok(b)) {
            return Err(format!("A button needs 1 to {MAX_LABEL} characters of text and an https address."));
        }
        // a blank button is left out, and a filled one moves up
        let filled: Vec<Button> = self.buttons.iter().filter(|b| !b.label.is_empty()).cloned().collect();
        self.buttons = [filled.first().cloned().unwrap_or_default(), filled.get(1).cloned().unwrap_or_default()];
        match self.timing {
            Timing::Since | Timing::Until => {
                self.moment = self.moment.trim().to_owned();
                let Some(at) = moment_ms(&self.moment) else {
                    return Err("Write the time as 2026-12-20 20:30, on this computer's clock.".into());
                };
                if self.timing == Timing::Since && at > now_ms() {
                    return Err("A time you count from has to be in the past.".into());
                }
                if self.timing == Timing::Until && at <= now_ms() {
                    return Err("The countdown time has already passed.".into());
                }
            }
            Timing::Off | Timing::SinceShown => {}
        }
        let has_text = self.lines.iter().any(|l| !l.is_empty());
        if !has_text && self.large_image.is_empty() && self.small_image.is_empty() {
            return Err("Write at least one line of text or an image.".into());
        }
        Ok(self)
    }
}

/// One change made in the status editor.
#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    Name(String),
    AppId(String),
    Kind(Kind),
    Line(usize, String),
    LargeImage(String),
    LargeText(String),
    SmallImage(String),
    SmallText(String),
    Timing(Timing),
    Moment(String),
    ButtonLabel(usize, String),
    ButtonUrl(usize, String),
}

impl ManualPreset {
    pub fn set(&mut self, field: Field) {
        match field {
            Field::Name(v) => self.name = v,
            Field::AppId(v) => self.app_id = v,
            Field::Kind(v) => self.kind = v,
            Field::Line(i, v) => self.lines[i] = v,
            Field::LargeImage(v) => self.large_image = v,
            Field::LargeText(v) => self.large_text = v,
            Field::SmallImage(v) => self.small_image = v,
            Field::SmallText(v) => self.small_text = v,
            Field::Timing(v) => self.timing = v,
            Field::Moment(v) => self.moment = v,
            Field::ButtonLabel(i, v) => self.buttons[i].label = v,
            Field::ButtonUrl(i, v) => self.buttons[i].url = v,
        }
    }
}

/// A status open in the editor: new, or from the list or an import. `error` is why the last save failed.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub original: Option<String>,
    pub preset: ManualPreset,
    pub error: Option<String>,
}

#[derive(Serialize)]
struct Shared {
    format: String,
    version: u32,
    status: ManualPreset,
}

/// The status as text another user can import.
pub fn export(p: &ManualPreset) -> String {
    let shared = Shared { format: SHARED_FORMAT.into(), version: SHARED_VERSION, status: p.clone() };
    serde_json::to_string_pretty(&shared).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(name: &str) -> ManualPreset {
        ManualPreset { name: name.into(), app_id: "1582017061297848428".into(), lines: ["Chapter 3".into(), String::new()], ..Default::default() }
    }

    #[test]
    fn a_status_needs_a_valid_app_some_text_or_an_image_and_valid_buttons() {
        assert_eq!(status(" Reading ").validated().unwrap().name, "Reading");
        assert!(ManualPreset { app_id: "12".into(), ..status("A") }.validated().is_err());
        assert!(ManualPreset { lines: Default::default(), ..status("A") }.validated().is_err(), "nothing to show");
        let image_only = ManualPreset { lines: Default::default(), large_image: "https://x.io/a.png".into(), ..status("A") };
        assert!(image_only.validated().is_ok());
        let half = ManualPreset { buttons: [Button { label: "Listen".into(), url: "http://x.io".into() }, Button::default()], ..status("A") };
        assert!(half.validated().is_err(), "a button needs https");
        let second = ManualPreset { buttons: [Button::default(), Button { label: "Open".into(), url: "https://x.io".into() }], ..status("A") };
        assert_eq!(second.validated().unwrap().buttons[0].label, "Open", "a filled button moves up");
    }

    #[test]
    fn a_rename_replaces_the_old_name_and_the_limit_holds() {
        let mut m = Manual::default();
        m.save(status("A"), None).unwrap();
        m.show("A", 0);
        m.save(status("B"), Some("A")).unwrap();
        assert!(m.find("A").is_none() && m.find("B").is_some());
        assert_eq!(m.active.as_deref(), Some("B"));
        for i in 1..MAX_PRESETS {
            m.save(status(&format!("S{i}")), None).unwrap();
        }
        assert!(m.save(status("Too many"), None).is_err());
    }

    #[test]
    fn a_status_exports_as_text_with_its_format_name() {
        let p = status("A").validated().unwrap();
        let text = export(&p);
        assert!(text.contains(SHARED_FORMAT));
        assert!(text.contains("\"name\": \"A\""));
    }

    #[test]
    fn deleting_a_status_stops_showing_it() {
        let mut m = Manual::default();
        m.save(status("A"), None).unwrap();
        m.show("A", 5);
        assert_eq!(m.current().unwrap().1, 5, "counts from when it was turned on");
        m.delete("A");
        assert!(m.current().is_none());
    }

    #[test]
    fn a_clock_counts_from_a_set_time_or_counts_down_to_it() {
        let mut p = status("A");
        assert_eq!(p.clock(1_000, 2_000), Clock::Off);
        p.timing = Timing::SinceShown;
        assert_eq!(p.clock(1_000, 2_000), Clock::From(1_000));
        p.timing = Timing::Since;
        p.moment = "2000-01-01 00:00".into();
        assert_eq!(p.clock(1_000, 2_000), Clock::From(moment_ms("2000-01-01 00:00").unwrap()));
        p.timing = Timing::Until;
        p.moment = "2999-01-01 00:00".into();
        let end = moment_ms("2999-01-01 00:00").unwrap();
        assert_eq!(p.clock(1_000, 2_000), Clock::Until(end));
        assert_eq!(p.clock(end, end + 1), Clock::Off, "a passed countdown stops");
    }

    #[test]
    fn a_set_time_is_checked_when_saved() {
        let since_future = ManualPreset { timing: Timing::Since, moment: "2999-01-01 00:00".into(), ..status("A") };
        assert!(since_future.validated().is_err());
        let bad_text = ManualPreset { timing: Timing::Until, moment: "tomorrow".into(), ..status("A") };
        assert!(bad_text.validated().is_err());
        let countdown = ManualPreset { timing: Timing::Until, moment: "2999-01-01 00:00".into(), ..status("A") };
        assert!(countdown.validated().is_ok());
    }
}
