//! Netflix

use super::Site;
use crate::sources::Info;

pub static SITE: Site = Site {
    info: Info {
        key: "netflix",
        name: "Netflix",
        service: "Netflix",
        video: true,
        domain: "netflix.com",
        links: &["https://www.netflix.com/"],
        play_label: "Watch on Netflix",
    },
    host: "www.netflix.com",
    subdomains: false,
    images: &[],
};
