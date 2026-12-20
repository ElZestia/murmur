//! Dota 2 match status from Valve's Game State Integration (GSI): Dota POSTs JSON to a local URL
//! while a match runs. Only the player's own hero, score and match clock are reported.

use crate::link::APP_ID;
use crate::logs;
use crate::manual::{Clock, Kind};
use crate::presence::{Card, Own, Service, Under};
use crate::source::Track;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// shortcut: fixed port; a clash stops the receiver (logged), so it would need a setting then.
pub const PORT: u16 = 47832;
/// The cfg asks for a report every 5 s; silence for this long means the match or the game is gone.
const STALE: Duration = Duration::from_secs(20);
const MAX_BODY: usize = 32 * 1024;
const CFG_NAME: &str = "gamestate_integration_murmur.cfg";
const HERO_IMG: &str = "https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes";

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub match_id: String,
    pub hero: String, // internal short name, e.g. "axe"; empty before a hero is picked
    pub level: u64,
    pub kda: (u64, u64, u64),
    pub team: String, // "radiant" / "dire", empty when unknown
    pub state: String,
    pub win_team: String, // "none" until the ancient falls
    pub clock: i64,       // seconds on the match clock, negative before the horn
    pub paused: bool,
    pub start_ms: i64, // unix ms the match clock read 0, from when the report came in
}

static LATEST: Mutex<Option<(Match, Instant)>> = Mutex::new(None);

/// A GSI report to a `Match`. `None` when the token is wrong or there is no `map` section (a menu report).
pub fn parse(body: &str, token: &str, now_ms: i64) -> Option<Match> {
    let v: Value = serde_json::from_str(body).ok()?;
    if token.is_empty() || v["auth"]["token"].as_str() != Some(token) {
        return None;
    }
    let map = v.get("map")?;
    let clock = map["clock_time"].as_f64()? as i64;
    let n = |x: &Value| x.as_u64().unwrap_or(0);
    Some(Match {
        match_id: map["matchid"].as_str().unwrap_or_default().into(),
        hero: v["hero"]["name"].as_str().unwrap_or_default().trim_start_matches("npc_dota_hero_").into(),
        level: n(&v["hero"]["level"]),
        kda: (n(&v["player"]["kills"]), n(&v["player"]["deaths"]), n(&v["player"]["assists"])),
        team: v["player"]["team_name"].as_str().unwrap_or_default().into(),
        state: map["game_state"].as_str().unwrap_or_default().trim_start_matches("DOTA_GAMERULES_STATE_").into(),
        win_team: map["win_team"].as_str().unwrap_or("none").into(),
        clock,
        paused: map["paused"].as_bool().unwrap_or(false),
        start_ms: now_ms - clock * 1000,
    })
}

/// "shadow_fiend" -> "Shadow Fiend"; the internal names that differ from the in-game name are listed.
pub fn hero_name(short: &str) -> String {
    let fixed = match short {
        "nevermore" => "Shadow Fiend",
        "antimage" => "Anti-Mage",
        "zuus" => "Zeus",
        "skeleton_king" => "Wraith King",
        "obsidian_destroyer" => "Outworld Destroyer",
        "necrolyte" => "Necrophos",
        "wisp" => "Io",
        "rattletrap" => "Clockwerk",
        "abyssal_underlord" => "Underlord",
        "vengefulspirit" => "Vengeful Spirit",
        "doom_bringer" => "Doom",
        "magnataur" => "Magnus",
        "shredder" => "Timbersaw",
        "treant" => "Treant Protector",
        "life_stealer" => "Lifestealer",
        "queenofpain" => "Queen of Pain",
        "furion" => "Nature's Prophet",
        "windrunner" => "Windranger",
        "centaur" => "Centaur Warrunner",
        "keeper_of_the_light" => "Keeper of the Light",
        "legion_commander" => "Legion Commander",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.into();
    }
    short
        .split('_')
        .map(|w| w.chars().next().map_or(String::new(), |c| c.to_uppercase().chain(w.chars().skip(1)).collect()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The card and the stand-in track (its key changes when the card should be sent again).
pub fn show(m: &Match, now_ms: i64) -> (Track, Card) {
    let hero = (!m.hero.is_empty()).then(|| hero_name(&m.hero));
    let (kills, deaths, assists) = m.kda;
    let in_play = m.state == "GAME_IN_PROGRESS";
    let line1 = match m.state.as_str() {
        "POST_GAME" if m.win_team != "none" && !m.team.is_empty() => if m.win_team == m.team { "Won" } else { "Lost" }.to_string(),
        "POST_GAME" => "Match over".into(),
        "HERO_SELECTION" if hero.is_none() => "Picking a hero".into(),
        "GAME_IN_PROGRESS" => format!("Lvl {} · {kills}/{deaths}/{assists}", m.level),
        _ => "Getting ready".into(),
    };
    let line0 = hero.clone().unwrap_or_else(|| "Dota 2".into());
    // a negative clock (before the horn) and a paused match show no running time
    let clock = if in_play && !m.paused && m.clock >= 0 { Clock::From(m.start_ms) } else { Clock::Off };
    let team = match m.team.as_str() {
        "radiant" => "Radiant",
        "dire" => "Dire",
        _ => "",
    };
    let track = Track {
        title: format!("dota:{}:{}:{}:{kills}/{deaths}/{assists}:{}:{}:{}", m.match_id, m.hero, m.level, m.state, m.paused, m.win_team),
        artist: String::new(),
        album: String::new(),
        duration: 0.0,
        position: (now_ms - m.start_ms).max(0) as f64 / 1000.0, // so Shown's start lands on the match clock's zero
        paused: false,
    };
    let card = Card {
        lines: [line0.clone(), line1, String::new()],
        under: Under::First,
        under_text: line0,
        link: None,
        buttons: Vec::new(),
        large_image: hero.is_some().then(|| format!("{HERO_IMG}/{}.png", m.hero)),
        paused: false,
        position: track.position,
        duration: 0.0,
        progress_bar: false,
        source: Service { name: "Dota 2".into(), video: false, icon: String::new() },
        own: Some(Own {
            app_id: APP_ID.into(),
            kind: Kind::Playing,
            large_text: if team.is_empty() { "Dota 2".into() } else { format!("Dota 2 · {team}") },
            small_image: None,
            small_text: String::new(),
            clock,
        }),
    };
    (track, card)
}

/// The match on show now, `None` when Dota has not reported lately.
pub fn current(now_ms: i64) -> Option<(Track, Card)> {
    let guard = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    let (m, at) = guard.as_ref()?;
    (at.elapsed() < STALE).then(|| show(m, now_ms))
}

/// Starts the receiver and writes Dota's cfg. A taken port is logged and the app carries on without it.
pub fn start(token: String) {
    install_cfg(&token);
    match TcpListener::bind(("127.0.0.1", PORT)) {
        Ok(listener) => {
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    handle(stream, &token);
                }
            });
        }
        Err(e) => logs::push(&format!("Dota receiver not started on port {PORT}: {e}")),
    }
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
    let now = crate::manual::now_ms();
    match parse(&String::from_utf8_lossy(&body), token, now) {
        Some(m) => {
            let mut latest = LATEST.lock().unwrap_or_else(|e| e.into_inner());
            if latest.as_ref().is_none_or(|(old, _)| old.match_id != m.match_id || old.state != m.state) {
                logs::push(&format!("Dota reports: match {} {} {}", m.match_id, m.state, m.hero));
            }
            *latest = Some((m, Instant::now()));
        }
        None => logs::push("Dota report ignored: wrong token or no match data (restart Dota if the cfg was just written)"),
    }
    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
}

fn cfg_text(token: &str) -> String {
    format!(
        "\"Murmur\"\n{{\n  \"uri\" \"http://127.0.0.1:{PORT}/\"\n  \"timeout\" \"5.0\"\n  \"buffer\" \"0.1\"\n  \"throttle\" \"0.5\"\n  \"heartbeat\" \"5.0\"\n  \"data\"\n  {{\n    \"provider\" \"1\"\n    \"map\" \"1\"\n    \"player\" \"1\"\n    \"hero\" \"1\"\n  }}\n  \"auth\"\n  {{\n    \"token\" \"{token}\"\n  }}\n}}\n"
    )
}

/// Puts Dota's cfg in the default Steam library. shortcut: a library on another drive is not searched;
/// the log says where to copy the file by hand. Dota reads the cfg at launch, so the first install needs a Dota restart.
fn install_cfg(token: &str) {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    let mut roots = vec![
        home.join("Library/Application Support/Steam"),
        home.join(".steam/steam"),
        home.join(".local/share/Steam"),
    ];
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        roots.extend(std::env::var_os(var).map(|p| PathBuf::from(p).join("Steam")));
    }
    let Some(cfg) = roots.into_iter().map(|r| r.join("steamapps/common/dota 2 beta/game/dota/cfg")).find(|p| p.is_dir()) else {
        logs::push(&format!("Dota not found in the default Steam library; to track matches put {CFG_NAME} in game/dota/cfg/gamestate_integration of your Dota 2 folder"));
        return;
    };
    let dir = cfg.join("gamestate_integration");
    let (file, text) = (dir.join(CFG_NAME), cfg_text(token));
    if std::fs::read_to_string(&file).is_ok_and(|old| old == text) {
        return;
    }
    match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, text)) {
        Ok(()) => logs::push(&format!("Wrote Dota cfg {} (restart Dota 2 to pick it up)", file.display())),
        Err(e) => logs::push(&format!("Could not write the Dota cfg: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;

    fn report(state: &str, clock: i64, hero: &str) -> String {
        serde_json::json!({
            "auth": {"token": "t"},
            "map": {"matchid": "77", "clock_time": clock, "game_state": format!("DOTA_GAMERULES_STATE_{state}"), "paused": false, "win_team": "none"},
            "player": {"team_name": "radiant", "kills": 3, "deaths": 1, "assists": 5},
            "hero": {"name": hero, "level": 12}
        })
        .to_string()
    }

    #[test]
    fn rejects_wrong_token_and_menu_reports() {
        assert!(parse(&report("GAME_IN_PROGRESS", 0, "npc_dota_hero_axe"), "other", NOW).is_none());
        assert!(parse(r#"{"auth":{"token":"t"},"provider":{}}"#, "t", NOW).is_none());
        assert!(parse(&report("GAME_IN_PROGRESS", 0, "npc_dota_hero_axe"), "", NOW).is_none());
    }

    #[test]
    fn a_running_match_shows_hero_score_and_clock() {
        let m = parse(&report("GAME_IN_PROGRESS", 754, "npc_dota_hero_nevermore"), "t", NOW).unwrap();
        let (_, c) = show(&m, NOW);
        assert_eq!(c.lines, ["Shadow Fiend", "Lvl 12 · 3/1/5", ""]);
        assert!(c.large_image.unwrap().ends_with("/nevermore.png"));
        assert_eq!(c.own.unwrap().clock, Clock::From(NOW - 754_000));
    }

    #[test]
    fn hero_pick_and_pause_show_no_hero_or_clock() {
        let m = parse(&report("HERO_SELECTION", -30, ""), "t", NOW).unwrap();
        let (_, c) = show(&m, NOW);
        assert_eq!((c.lines[0].as_str(), c.lines[1].as_str()), ("Dota 2", "Picking a hero"));
        assert!(c.large_image.is_none() && c.own.unwrap().clock == Clock::Off);

        let mut m = parse(&report("GAME_IN_PROGRESS", 100, "npc_dota_hero_axe"), "t", NOW).unwrap();
        m.paused = true;
        assert_eq!(show(&m, NOW).1.own.unwrap().clock, Clock::Off);
    }

    #[test]
    fn names_and_result() {
        assert_eq!(hero_name("shadow_fiend"), "Shadow Fiend");
        assert_eq!(hero_name("antimage"), "Anti-Mage");
        let mut m = parse(&report("POST_GAME", 2000, "npc_dota_hero_axe"), "t", NOW).unwrap();
        m.win_team = "radiant".into();
        assert_eq!(show(&m, NOW).1.lines[1], "Won");
    }
}
