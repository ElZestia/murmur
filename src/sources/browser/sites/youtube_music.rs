//! YouTube Music

use super::Site;
use crate::sources::Info;

pub static SITE: Site = Site {
    info: Info {
        key: "youtube-music",
        name: "YouTube Music",
        service: "YouTube Music",
        video: false,
        domain: "music.youtube.com",
        links: &["https://music.youtube.com/"],
        play_label: "Play on YouTube Music",
    },
    host: "music.youtube.com",
    subdomains: false,
    images: &["https://i.ytimg.com/", "https://lh3.googleusercontent.com/", "https://yt3.ggpht.com/"],
};
