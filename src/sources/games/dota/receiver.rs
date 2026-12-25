//! The local receiver Dota 2 posts its reports to, and the latest one.

use super::{Farm, Match, parse};
use crate::logs;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// shortcut: fixed port; a clash stops the receiver (logged), so it would need a setting then.
pub const PORT: u16 = 47832;
/// The cfg asks for a report every 5 s; silence for this long means the match or the game is gone.
const STALE: Duration = Duration::from_secs(20);
const MAX_BODY: usize = 32 * 1024;
/// Last hits and GPM move all the time; stepping them keeps Discord from being sent an update every second.
const FARM_STEP: Duration = Duration::from_secs(15);

/// The farm numbers on show, the match they belong to and when they were taken.
static FARM: Mutex<Option<(String, Farm, Instant)>> = Mutex::new(None);
static LATEST: Mutex<Option<(Match, Instant)>> = Mutex::new(None);
static TOKEN: Mutex<String> = Mutex::new(String::new());
static PORT_ERROR: Mutex<bool> = Mutex::new(false);
static LAST_REPORT: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether a report carries Murmur's token. Reports from the main menu do too, but hold no match.
fn trusted(body: &str, token: &str) -> bool {
    let sent = serde_json::from_str::<Value>(body).ok();
    !token.is_empty() && sent.is_some_and(|v| v["auth"]["token"].as_str() == Some(token))
}

/// Whether a trusted report comes from the main menu, where Dota sends no map.
pub(super) fn in_menu(body: &str) -> bool {
    serde_json::from_str::<Value>(body).is_ok_and(|v| v["map"].as_object().is_none_or(|m| m.is_empty()))
}

/// Keeps the farm numbers of a match for `FARM_STEP` before taking new ones.
fn step_farm(shown: &mut Option<(String, Farm, Instant)>, m: &mut Match, now: Instant) {
    match shown {
        Some((id, farm, at)) if *id == m.match_id && now.duration_since(*at) < FARM_STEP => m.farm = *farm,
        _ => *shown = Some((m.match_id.clone(), m.farm, now)),
    }
}

/// The match on now, or the main menu; `None` when Dota has not reported lately.
pub fn live() -> Option<Match> {
    let guard = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    let (m, at) = guard.as_ref()?;
    (at.elapsed() < STALE).then(|| m.clone())
}

/// Starts the receiver. A taken port is logged and shown in Settings, and the app carries on without it.
pub fn start(token: String) {
    set_token(token);
    match TcpListener::bind(("127.0.0.1", PORT)) {
        Ok(listener) => {
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let token = TOKEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    handle(stream, &token);
                }
            });
        }
        Err(e) => {
            logs::push(&format!("Dota receiver not started on port {PORT}: {e}"));
            *PORT_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = true;
        }
    }
}

/// The token reports must carry from now on. A config written with the old one has to be updated.
pub fn set_token(token: String) {
    *TOKEN.lock().unwrap_or_else(|e| e.into_inner()) = token;
}

fn handle(mut stream: TcpStream, token: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let Ok(clone) = stream.try_clone() else { return };
    let mut reader = BufReader::new(clone.take(MAX_BODY as u64 * 2));
    let mut len = 0usize;
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap_or(0) > 0 {
        if let Some((name, value)) = line.trim_end().split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            len = value.trim().parse().unwrap_or(0);
        }
        if line.trim_end().is_empty() {
            break;
        }
        line.clear();
    }
    if len == 0 || len > MAX_BODY {
        return;
    }
    let mut body = vec![0u8; len];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let now = crate::presence::manual::now_ms();
    let body = String::from_utf8_lossy(&body);
    let known = trusted(&body, token);
    if known {
        *LAST_REPORT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }
    match parse(&body, token, now) {
        Some(mut m) => {
            step_farm(&mut FARM.lock().unwrap_or_else(|e| e.into_inner()), &mut m, Instant::now());
            let mut latest = LATEST.lock().unwrap_or_else(|e| e.into_inner());
            if latest.as_ref().is_none_or(|(old, _)| old.match_id != m.match_id || old.state != m.state) {
                logs::push(&format!("Dota reports: match {} {} {}", m.match_id, m.state, m.hero));
            }
            *latest = Some((m, Instant::now()));
        }
        None if known && in_menu(&body) => *LATEST.lock().unwrap_or_else(|e| e.into_inner()) = Some((Match::menu(), Instant::now())),
        None if known => {} // a match still loading, without a clock yet
        None => logs::push("Dota report ignored: wrong token (update the config in Settings > Sources > Dota 2, then restart Dota)"),
    }
    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
}

/// Reports as they stand now: how long since the last trusted one, and whether the port was taken.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reports {
    pub since: Option<Duration>,
    pub port_taken: bool,
}

impl Reports {
    pub fn live(&self) -> bool {
        self.since.is_some_and(|d| d < STALE)
    }
}

pub fn reports() -> Reports {
    let since = LAST_REPORT.lock().unwrap_or_else(|e| e.into_inner()).map(|at| at.elapsed());
    Reports { since, port_taken: *PORT_ERROR.lock().unwrap_or_else(|e| e.into_inner()) }
}

/// Drops the time of the last report, which says nothing about a config written since.
pub(super) fn forget_last_report() {
    *LAST_REPORT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_report_counts_as_contact_only_with_the_right_token() {
        let menu = r#"{"auth":{"token":"t"},"provider":{}}"#;
        assert!(trusted(menu, "t"));
        assert!(!trusted(menu, "other") && !trusted(r#"{"auth":{"token":""}}"#, "") && !trusted("not json", "t"));
    }

    #[test]
    fn farm_moves_in_steps_and_restarts_with_a_match() {
        let (t0, mut shown) = (Instant::now(), None);
        let mut at = |id: &str, last_hits, secs| {
            let mut m = Match { match_id: id.into(), farm: Farm { last_hits, gpm: 0 }, ..Match::sample(0) };
            step_farm(&mut shown, &mut m, t0 + Duration::from_secs(secs));
            m.farm.last_hits
        };
        assert_eq!([at("1", 10, 0), at("1", 14, 5), at("1", 20, 15), at("2", 0, 16)], [10, 10, 20, 0]);
    }
}
