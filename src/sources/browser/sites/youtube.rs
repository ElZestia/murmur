//! YouTube

use super::Site;
use crate::sources::Info;

pub static SITE: Site = Site {
    info: Info {
        key: "youtube",
        name: "YouTube",
        service: "YouTube",
        video: true,
        domain: "youtube.com",
        links: &["https://www.youtube.com/", "https://youtube.com/"],
        play_label: "Play on YouTube",
    },
    host: "www.youtube.com",
    subdomains: false,
    images: &["https://i.ytimg.com/"],
};
