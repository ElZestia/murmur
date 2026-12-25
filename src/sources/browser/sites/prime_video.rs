//! Prime Video

use super::Site;
use crate::sources::Info;

pub static SITE: Site = Site {
    info: Info {
        key: "prime-video",
        name: "Prime Video",
        service: "Prime Video",
        video: true,
        domain: "primevideo.com",
        links: &["https://www.primevideo.com/"],
        play_label: "Watch on Prime Video",
    },
    host: "www.primevideo.com",
    subdomains: false,
    images: &[],
};
