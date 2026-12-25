//! The Song lookup page: which store covers and links come from.

use super::Ctx;
use super::status::cover_section;
use super::widgets::{Choice, field, note, pick, section};
use crate::Message;
use crate::media::cover::STOREFRONTS;
use crate::settings::Edit;
use iced::Element;

fn store_label(code: &str, region: Option<&str>) -> String {
    match (code, region) {
        ("auto", Some(r)) => format!("Your computer's region ({})", r.to_uppercase()),
        ("auto", None) => "Your computer's region (not known, uses US)".into(),
        (code, _) => code.to_uppercase(),
    }
}

pub fn page(ctx: &Ctx) -> Vec<Element<'static, Message>> {
    let s = &ctx.settings;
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
    vec![lookup_section, cover_section(s)]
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
}
