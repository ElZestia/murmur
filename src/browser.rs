//! Receives what YouTube or YouTube Music is playing from the browser extension.
//! The extension POSTs JSON to `http://127.0.0.1:PORT/state` with the token in `X-Token`.
//! Nothing else on this computer can set the state, and only the latest report counts.

use crate::logs;
use crate::source::Track;
use serde::Deserialize;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The port the extension posts to. shortcut: fixed port; a clash stops the receiver (logged), so it would need a setting then.
pub const PORT: u16 = 47831;
/// A report older than this means the tab is gone or stopped reporting.
const STALE: Duration = Duration::from_secs(10);
/// The largest report the receiver reads. A track report is a few hundred bytes.
const MAX_BODY: usize = 4096;

/// The latest report and when it came in. `None` = nothing is playing in the browser.
static LATEST: Mutex<Option<(Option<Playing>, Instant)>> = Mutex::new(None);

#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    clear: bool,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    album: String,
    #[serde(default)]
    duration: f64,
    #[serde(default)]
    position: f64,
    #[serde(default)]
    paused: bool,
    #[serde(default)]
    thumbnail: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    source: String,
}

/// A track the browser is playing, with the YouTube page it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Playing {
    pub track: Track,
    pub thumbnail: String, // empty when the report had none, or one that is not YouTube's image
    pub url: String,       // the watch page, https only; empty when not valid
    pub source: String,    // the page's host from the extension, e.g. music.youtube.com
}

/// Images the app will fetch: YouTube's own thumbnails, the Google image hosts YouTube Music uses, and Crunchyroll's image host.
fn trusted_image(url: &str) -> bool {
    ["https://i.ytimg.com/", "https://lh3.googleusercontent.com/", "https://yt3.ggpht.com/", "https://imgsrv.crunchyroll.com/"].iter().any(|host| url.starts_with(host))
}

/// `Some(None)` is a clear, `Some(Some(playing))` a track, `None` a report that is not valid.
pub fn parse(body: &str) -> Option<Option<Playing>> {
    let r: Report = serde_json::from_str(body).ok()?;
    if r.clear {
        return Some(None);
    }
    if r.title.trim().is_empty() || !r.duration.is_finite() || !r.position.is_finite() || r.duration < 0.0 {
        return None;
    }
    let position = r.position.max(0.0);
    let position = if r.duration > 0.0 { position.min(r.duration) } else { position };
    // the app fetches the image and opens the link, so only known YouTube image hosts and https links are kept
    let thumbnail = if trusted_image(&r.thumbnail) { r.thumbnail } else { String::new() };
    let url = if r.url.starts_with("https://") { r.url } else { String::new() };
    let track = Track { title: r.title, artist: r.artist, album: r.album, duration: r.duration, position, paused: r.paused };
    Some(Some(Playing { track, thumbnail, url, source: r.source }))
}

/// A fresh random token of 64 hex characters, made by the OS. Created once and kept in the settings.
pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the OS random source is available");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The token the extension must send. Starts empty, so nothing is accepted until the app sets it.
static TOKEN: Mutex<String> = Mutex::new(String::new());

/// Sets the token the receiver accepts. Calling it again makes the old token stop working.
pub fn set_token(token: String) {
    *TOKEN.lock().unwrap_or_else(|e| e.into_inner()) = token;
}

fn current_token() -> String {
    TOKEN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Starts the receiver on its own thread. A port that is taken is logged and the app carries on without it.
pub fn start() {
    match TcpListener::bind(("127.0.0.1", PORT)) {
        Ok(listener) => {
            std::thread::spawn(move || serve(listener));
        }
        Err(e) => logs::push(&format!("Browser receiver not started on port {PORT}: {e}")),
    }
}

fn serve(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        handle(stream);
    }
}

/// Reads one request, answers it, and returns the status line sent back.
fn handle(mut stream: TcpStream) -> &'static str {
    let token = current_token();
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let Ok(clone) = stream.try_clone() else { return "" };
    // capped, so a client that never ends a line cannot grow the buffer
    let mut reader = BufReader::new(clone.take(MAX_BODY as u64 * 4));

    let mut request = String::new();
    if reader.read_line(&mut request).unwrap_or(0) == 0 {
        return "";
    }
    let (mut len, mut authorized) = (0usize, false);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return "";
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            match name.trim().to_ascii_lowercase().as_str() {
                "content-length" => len = value.trim().parse().unwrap_or(0),
                "x-token" => authorized = !token.is_empty() && value.trim() == token,
                _ => {}
            }
        }
    }

    let status = if len > MAX_BODY {
        "413 Payload Too Large"
    } else {
        // read the body before answering, so a rejected request does not reset the connection mid-reply
        let mut body = vec![0u8; len];
        if reader.read_exact(&mut body).is_err() {
            return "";
        }
        if !authorized {
            logs::push("Browser report refused: wrong token (copy it again from Settings into the extension)");
            "401 Unauthorized"
        } else if !request.starts_with("POST /state ") {
            "404 Not Found"
        } else {
            let text = String::from_utf8_lossy(&body).into_owned();
            match parse(&text) {
                Some(report) => {
                    let mut latest = LATEST.lock().unwrap_or_else(|e| e.into_inner());
                    let before = latest.as_ref().and_then(|(p, _)| p.as_ref().map(|p| p.track.title.clone()));
                    let after = report.as_ref().map(|p| p.track.title.clone());
                    if before != after {
                        logs::push(&match &after {
                            Some(title) => format!("Browser reports: {title}, received {text}"),
                            None => "Browser reports: nothing playing".to_string(),
                        });
                    }
                    *latest = Some((report, Instant::now()));
                    "204 No Content"
                }
                None => {
                    logs::push("Browser report refused: not valid JSON for a track");
                    "400 Bad Request"
                }
            }
        }
    };
    let _ = stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
    status
}

/// The sites the app can switch off: the key kept in the settings and the name shown.
pub const SITES: [(&str, &str); 5] = [
    ("youtube", "YouTube"),
    ("youtube-music", "YouTube Music"),
    ("crunchyroll", "Crunchyroll"),
    ("netflix", "Netflix"),
    ("prime-video", "Prime Video"),
];

/// The key of the site a report came from; any other host is a YouTube video, as in `presence::service`.
pub fn site_key(source: &str) -> &'static str {
    match source {
        "music.youtube.com" => "youtube-music",
        "www.netflix.com" => "netflix",
        "www.primevideo.com" => "prime-video",
        s if s.ends_with("crunchyroll.com") => "crunchyroll",
        _ => "youtube",
    }
}

/// What the browser is playing now, with the position moved on to now. `None` when nothing reported lately,
/// or when the site it came from is in `disabled`.
pub fn now_playing(disabled: &[String]) -> Option<Track> {
    let guard = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    let (report, at) = guard.as_ref()?;
    let playing = report.as_ref()?;
    if disabled.iter().any(|k| k == site_key(&playing.source)) {
        return None;
    }
    current(&playing.track, *at)
}

/// The YouTube page of this title, while that title is still playing in the browser.
pub fn page_for(title: &str) -> Option<Playing> {
    let guard = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    let (report, at) = guard.as_ref()?;
    let p = report.as_ref()?;
    (p.track.title == title && current(&p.track, *at).is_some()).then(|| p.clone())
}

/// The settings key of the source a track plays from: its site, or the desktop app when no page reports it.
pub fn source_of(title: &str) -> &'static str {
    page_for(title).map_or(crate::settings::DESKTOP, |p| site_key(&p.source))
}

/// The JPEG thumbnail of a YouTube watch page, for when the browser's artwork cannot be read. `None` for other links.
pub fn video_thumbnail(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    let id = query.split('&').find_map(|p| p.strip_prefix("v="))?;
    let valid = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
}

/// The track as it is now, given the report it came with. A playing track moves on by the time since the report.
fn current(t: &Track, at: Instant) -> Option<Track> {
    let age = at.elapsed();
    if age > STALE {
        return None;
    }
    let mut t = t.clone();
    if !t.paused && t.duration > 0.0 {
        t.position = (t.position + age.as_secs_f64()).min(t.duration);
    }
    Some(t)
}

#[cfg(test)]
mod tests {
    #[test]
    fn hosts_map_to_the_same_site_as_the_app_names() {
        assert_eq!(super::site_key("music.youtube.com"), "youtube-music");
        assert_eq!(super::site_key("static.crunchyroll.com"), "crunchyroll");
        assert_eq!(super::site_key("www.netflix.com"), "netflix");
        assert_eq!(super::site_key("www.primevideo.com"), "prime-video");
        assert_eq!(super::site_key("www.youtube.com"), "youtube");
        assert_eq!(super::site_key("anything.else"), "youtube");
    }

    use super::*;
    use std::io::Read;

    fn song(paused: bool) -> Track {
        Track { title: "Hello".into(), artist: "Adele".into(), album: "25".into(), duration: 295.0, position: 30.0, paused }
    }

    #[test]
    fn parses_a_track_and_a_clear() {
        let body = r#"{"title":"Hello","artist":"Adele","album":"25","duration":295.0,"position":30.5,"paused":true}"#;
        assert_eq!(parse(body), Some(Some(Playing { track: Track { position: 30.5, paused: true, ..song(true) }, thumbnail: String::new(), url: String::new(), source: String::new() })));
        let page = parse(r#"{"title":"x","duration":5,"thumbnail":"https://i.ytimg.com/vi/a/hqdefault.jpg","url":"https://music.youtube.com/watch?v=a","source":"music.youtube.com"}"#).unwrap().unwrap();
        assert_eq!(page.source, "music.youtube.com");
        assert_eq!(parse(r#"{"clear":true}"#), Some(None));
        let page = parse(r#"{"title":"x","duration":5,"thumbnail":"https://i.ytimg.com/vi/a/hqdefault.jpg","url":"https://music.youtube.com/watch?v=a"}"#).unwrap().unwrap();
        assert_eq!(page.thumbnail, "https://i.ytimg.com/vi/a/hqdefault.jpg");
        assert_eq!(page.url, "https://music.youtube.com/watch?v=a");
        let unsafe_links = parse(r#"{"title":"x","duration":5,"thumbnail":"https://evil.example/x.jpg","url":"http://evil.example"}"#).unwrap().unwrap();
        assert!(unsafe_links.thumbnail.is_empty() && unsafe_links.url.is_empty());
        let music_art = parse(r#"{"title":"x","duration":5,"thumbnail":"https://lh3.googleusercontent.com/abc=w512"}"#).unwrap().unwrap();
        assert_eq!(music_art.thumbnail, "https://lh3.googleusercontent.com/abc=w512");
        let crunchy = parse(r#"{"title":"x","duration":5,"thumbnail":"https://imgsrv.crunchyroll.com/cdn-cgi/image/width=1200/a.jpg"}"#).unwrap().unwrap();
        assert!(!crunchy.thumbnail.is_empty());
    }

    #[test]
    fn rejects_bad_reports_and_clamps_the_position() {
        assert_eq!(parse("{not json"), None);
        assert_eq!(parse(r#"{"title":"  "}"#), None, "a track needs a title");
        assert_eq!(parse(r#"{"title":"x","duration":-1}"#), None);
        let past_end = parse(r#"{"title":"x","duration":100,"position":150}"#).unwrap().unwrap().track;
        assert_eq!(past_end.position, 100.0);
    }

    #[test]
    fn a_playing_track_moves_on_and_a_stale_one_is_dropped() {
        let three_ago = Instant::now() - Duration::from_secs(3);
        let moved = current(&song(false), three_ago).unwrap();
        assert!((moved.position - 33.0).abs() < 0.5);
        assert_eq!(current(&song(true), three_ago).unwrap().position, 30.0, "paused stays put");
        assert_eq!(current(&song(false), Instant::now() - Duration::from_secs(20)), None);
    }

    #[test]
    fn the_receiver_takes_only_the_right_token() {
        set_token("secret".into());
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || serve(listener));

        let post = |token: &str| {
            let body = r#"{"title":"Token test","duration":10,"position":1}"#;
            let mut s = TcpStream::connect(addr).unwrap();
            let req = format!("POST /state HTTP/1.1\r\nHost: x\r\nX-Token: {token}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            s.write_all(req.as_bytes()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out.lines().next().unwrap().to_string()
        };
        assert_eq!(post("wrong"), "HTTP/1.1 401 Unauthorized");
        assert_eq!(post("secret"), "HTTP/1.1 204 No Content");
        let t = LATEST.lock().unwrap().as_ref().and_then(|(r, _)| r.clone()).unwrap().track;
        assert_eq!(t.title, "Token test");
    }

    #[test]
    fn the_video_thumbnail_comes_from_the_watch_id() {
        assert_eq!(video_thumbnail("https://music.youtube.com/watch?v=abc-_9&list=x").as_deref(), Some("https://i.ytimg.com/vi/abc-_9/hqdefault.jpg"));
        assert_eq!(video_thumbnail("https://www.youtube.com/watch?v="), None);
        assert_eq!(video_thumbnail("https://www.youtube.com/watch?v=a/../b"), None, "only id characters are used");
        assert_eq!(video_thumbnail("https://example.com/page"), None);
    }

    #[test]
    fn new_tokens_are_64_hex_characters_and_differ() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 64);
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}
