//! The websites the browser extension reports, one file each. To add one, copy a site's file and
//! name it in the list below; the extension needs its reader too (see `browser-extension/README.md`).

use crate::sources::Info;

pub struct Site {
    pub info: Info,
    host: &'static str, // the page's host, as the extension reports it
    subdomains: bool,   // any host that ends with it counts too
    pub images: &'static [&'static str], // where its artwork is hosted; the app fetches no other
}

/// Declares each site's file and collects its `SITE`, so a site is named only once.
macro_rules! sites {
    ($($name:ident),* $(,)?) => {
        $(mod $name;)*

        /// Every site, in the order Settings lists them.
        pub static SITES: &[&Site] = &[$(&$name::SITE),*];
    };
}

sites! {
    youtube,
    youtube_music,
    crunchyroll,
    netflix,
    prime_video,
}

/// The site a report came from; any other host is a YouTube video.
pub fn for_host(host: &str) -> &'static Site {
    SITES.iter().copied().find(|s| host == s.host || (s.subdomains && host.ends_with(s.host))).unwrap_or(&youtube::SITE)
}

/// Whether the app may fetch this image: only from the hosts the sites above use.
pub fn trusted_image(url: &str) -> bool {
    SITES.iter().flat_map(|s| s.images).any(|host| url.starts_with(host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_find_their_site() {
        let key = |host| for_host(host).info.key;
        assert_eq!(key("music.youtube.com"), "youtube-music");
        assert_eq!(key("static.crunchyroll.com"), "crunchyroll");
        assert_eq!(key("www.netflix.com"), "netflix");
        assert_eq!(key("www.primevideo.com"), "prime-video");
        assert_eq!(key("www.youtube.com"), "youtube");
        assert_eq!(key("anything.else"), "youtube");
        assert!(SITES.iter().all(|s| key(s.host) == s.info.key));
    }
}
