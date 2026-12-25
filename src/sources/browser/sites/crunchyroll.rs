//! Crunchyroll

use super::Site;
use crate::sources::Info;

pub static SITE: Site = Site {
    info: Info {
        key: "crunchyroll",
        name: "Crunchyroll",
        service: "Crunchyroll",
        video: true,
        domain: "crunchyroll.com",
        links: &["https://www.crunchyroll.com/"],
        play_label: "Watch on Crunchyroll",
    },
    host: "crunchyroll.com",
    subdomains: true, // the player is an iframe on static.crunchyroll.com
    images: &["https://imgsrv.crunchyroll.com/"],
};
