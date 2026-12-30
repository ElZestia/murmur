//! The About page: which version is installed, whether a newer one is out, and the update check.

use super::Ctx;
use super::widgets::{field, note, pill, primary_pill, section, source_row};
use crate::Message;
use crate::settings::Edit;
use crate::settings::update::{self, Updates};
use crate::ui::theme::{INK, rgb};
use iced::Element;
use iced::widget::text;

fn value(s: String) -> Element<'static, Message> {
    text(s).size(13).color(rgb(INK)).into()
}

/// What the "Latest release" row says.
fn latest_text(u: &Updates, installed: &semver::Version) -> String {
    match (&u.latest, u.newer_than(installed)) {
        (Some(l), Some(_)) => format!("{} (newer)", l.version),
        (Some(l), None) => format!("{} (you are up to date)", l.version),
        (None, _) if u.checking => "Checking…".into(),
        (None, _) => "Not checked yet".into(),
    }
}

fn checked_text(u: &Updates) -> String {
    u.checked.map_or("Never".into(), |t| t.format("%Y-%m-%d %H:%M").to_string())
}

pub fn page(ctx: &Ctx) -> Vec<Element<'static, Message>> {
    let (u, installed) = (&ctx.updates, update::installed());
    let mut rows = vec![
        field("Installed", value(installed.to_string())),
        field("Latest release", value(latest_text(u, &installed))),
        field("Last checked", value(checked_text(u))),
        source_row("Check for updates automatically", ctx.settings.check_updates, Edit::CheckUpdates),
    ];
    if let Some(e) = &u.error {
        rows.push(note(e, true));
    }
    // while a check runs there is no button to press, so two can never start
    rows.push(if u.checking { note("Checking…", false) } else { pill("Check for updates", Message::Update(update::Msg::Check)) });
    if u.newer_than(&installed).is_some() {
        rows.push(primary_pill("View release", Message::Update(update::Msg::OpenRelease)));
    }
    rows.push(note("Murmur only looks at GitHub's list of releases. It never downloads or installs anything: View release opens the page in your browser.", false));
    vec![section("About Murmur", rows)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::update::{Latest, parse_release};

    fn known(tag: &str) -> Updates {
        let latest: Latest = parse_release(&format!(r#"{{"tag_name": "{tag}", "draft": false, "prerelease": false}}"#)).unwrap();
        Updates { latest: Some(latest), checked: Some(chrono::Local::now()), ..Default::default() }
    }

    #[test]
    fn the_latest_row_says_where_you_stand() {
        let here = semver::Version::new(0, 1, 1);
        assert_eq!(latest_text(&Updates::default(), &here), "Not checked yet");
        assert_eq!(latest_text(&Updates { checking: true, ..Default::default() }, &here), "Checking…");
        assert_eq!(latest_text(&known("v0.1.1"), &here), "0.1.1 (you are up to date)");
        assert_eq!(latest_text(&known("v0.2.0"), &here), "0.2.0 (newer)");
        assert_eq!(checked_text(&Updates::default()), "Never");
    }
}
