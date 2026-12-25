//! Dota 2 match status from Valve's Game State Integration (GSI): Dota POSTs JSON to a local URL
//! while a match runs. Only the player's own hero, score and match clock are reported.
//!
//! What the card shows by default at each stage:
//!
//! | Stage | Card |
//! | :-- | :-- |
//! | Main menu | In the main menu, only while no music or custom status shows |
//! | Hero selection | Picking a hero |
//! | Before the horn | Getting ready, with the hero once picked |
//! | In progress | Hero, level and score, with the portrait and a running match clock |
//! | Dead | The same card, with "Dead" before the score |
//! | Paused | The same card, with the clock stopped |
//! | Connection lost | Disconnected |
//! | After the match | Hero, then Won or Lost |
//!
//! Teammates and enemies are not available, and replays send nothing. A match takes priority over
//! music and custom statuses. The setup steps are on the Dota 2 page in Settings (`ui_dota.rs`).

use crate::link::APP_ID;
use crate::logs;
use crate::manual::{Clock, Kind};
use crate::presence::{Card, Own, Service, Under};
use crate::settings::{self, Detail, DotaLine, DotaLook, Listen};
use crate::source::Track;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// shortcut: fixed port; a clash stops the receiver (logged), so it would need a setting then.
pub const PORT: u16 = 47832;
/// The cfg asks for a report every 5 s; silence for this long means the match or the game is gone.
const STALE: Duration = Duration::from_secs(20);
const MAX_BODY: usize = 32 * 1024;
/// Last hits and GPM move all the time; stepping them keeps Discord from being sent an update every second.
const FARM_STEP: Duration = Duration::from_secs(15);
/// Stands in for Dota's own state names while no match is loaded.
const MENU: &str = "MENU";
const CFG_NAME: &str = "gamestate_integration_murmur.cfg";
const HERO_IMG: &str = "https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes";
/// The icon Discord itself shows for Dota 2.
const GAME_IMG: &str = "https://cdn.discordapp.com/app-icons/356875988589740042/6b4b3fa4c83555d3008de69d33a60588.png?size=512";

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub match_id: String,
    pub hero: String, // internal short name, e.g. "axe"; empty before a hero is picked
    pub level: u64,
    pub kda: (u64, u64, u64),
    pub farm: Farm,
    pub respawn: Option<u64>, // seconds until the hero is back; set only while dead
    pub team_score: Option<(u64, u64)>, // kills, Radiant then Dire
    pub team: String, // "radiant" / "dire", empty when unknown
    pub state: String,
    pub win_team: String, // "none" until the ancient falls
    pub clock: i64,       // seconds on the match clock, negative before the horn
    pub paused: bool,
    pub start_ms: i64, // unix ms the match clock read 0, from when the report came in
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Farm {
    pub last_hits: u64,
    pub gpm: u64,
}

/// The farm numbers on show, the match they belong to and when they were taken.
static FARM: Mutex<Option<(String, Farm, Instant)>> = Mutex::new(None);
static LATEST: Mutex<Option<(Match, Instant)>> = Mutex::new(None);

/// Whether a report carries Murmur's token. Reports from the main menu do too, but hold no match.
fn trusted(body: &str, token: &str) -> bool {
    let sent = serde_json::from_str::<Value>(body).ok();
    !token.is_empty() && sent.is_some_and(|v| v["auth"]["token"].as_str() == Some(token))
}

/// Whether a trusted report comes from the main menu, where Dota sends no map.
fn in_menu(body: &str) -> bool {
    serde_json::from_str::<Value>(body).is_ok_and(|v| v["map"].as_object().is_none_or(|m| m.is_empty()))
}

/// Keeps the farm numbers of a match for `FARM_STEP` before taking new ones.
fn step_farm(shown: &mut Option<(String, Farm, Instant)>, m: &mut Match, now: Instant) {
    match shown {
        Some((id, farm, at)) if *id == m.match_id && now.duration_since(*at) < FARM_STEP => m.farm = *farm,
        _ => *shown = Some((m.match_id.clone(), m.farm, now)),
    }
}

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
        farm: Farm { last_hits: n(&v["player"]["last_hits"]), gpm: n(&v["player"]["gpm"]) },
        respawn: (v["hero"]["alive"].as_bool() == Some(false)).then(|| n(&v["hero"]["respawn_seconds"])),
        team_score: map["radiant_score"].as_u64().zip(map["dire_score"].as_u64()),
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

/// The hero's portrait, or the game's icon without a hero: in the main menu and before a pick.
pub fn hero_image(short: &str) -> String {
    if short.is_empty() { GAME_IMG.into() } else { format!("{HERO_IMG}/{short}.png") }
}

impl Match {
    fn in_play(&self) -> bool {
        self.state == "GAME_IN_PROGRESS"
    }

    fn hero(&self) -> String {
        if self.hero.is_empty() { String::new() } else { hero_name(&self.hero) }
    }

    fn side(&self) -> &'static str {
        match self.team.as_str() {
            "radiant" => "Radiant",
            "dire" => "Dire",
            _ => "",
        }
    }

    fn game_and_side(&self) -> String {
        let side = self.side();
        if side.is_empty() { "Dota 2".into() } else { format!("Dota 2 · {side}") }
    }

    /// What is happening while there is no score to show: before the horn and after the match.
    fn stage(&self) -> &'static str {
        match self.state.as_str() {
            "POST_GAME" if self.win_team != "none" && !self.team.is_empty() => if self.win_team == self.team { "Won" } else { "Lost" },
            "POST_GAME" => "Match over",
            "HERO_SELECTION" if self.hero.is_empty() => "Picking a hero",
            "DISCONNECT" => "Disconnected",
            MENU => "In the main menu",
            _ => "Getting ready",
        }
    }

    pub fn is_menu(&self) -> bool {
        self.state == MENU
    }

    /// Dota 2 open with no match loaded.
    fn menu() -> Match {
        Match {
            match_id: String::new(),
            hero: String::new(),
            level: 0,
            kda: (0, 0, 0),
            farm: Farm::default(),
            respawn: None,
            team_score: None,
            team: String::new(),
            state: MENU.into(),
            win_team: "none".into(),
            clock: 0,
            paused: false,
            start_ms: 0,
        }
    }

    fn line(&self, line: DotaLine) -> String {
        let (k, d, a) = self.kda;
        let Farm { last_hits, gpm } = self.farm;
        match line {
            DotaLine::Hero => self.hero(),
            DotaLine::Team => self.side().into(),
            DotaLine::Game => "Dota 2".into(),
            DotaLine::HeroScore => [self.hero(), self.line(DotaLine::LevelScore)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" - "),
            DotaLine::Nothing => String::new(),
            _ if !self.in_play() => self.stage().into(),
            DotaLine::LevelScore => format!("Lvl {} · {k}/{d}/{a}", self.level),
            DotaLine::Level => format!("Lvl {}", self.level),
            DotaLine::Score => format!("{k}/{d}/{a}"),
            DotaLine::TeamScore => self.team_score.map_or(String::new(), |(r, d)| format!("Radiant {r} – {d} Dire")),
            DotaLine::LastHits => format!("{last_hits} last hits"),
            DotaLine::Gpm => format!("{gpm} GPM"),
            DotaLine::LastHitsGpm => format!("{last_hits} last hits · {gpm} GPM"),
        }
    }

    /// The match as the main window shows it, always in full: that window is only for the player.
    pub fn track(&self) -> Track {
        let hero = self.hero();
        // without a hero the title already names the game
        let album = if hero.is_empty() { self.side().into() } else { self.game_and_side() };
        Track {
            title: if hero.is_empty() { "Dota 2".into() } else { hero },
            // this window redraws all the time, so unlike Discord it can count down
            artist: match self.respawn.filter(|_| self.in_play()) {
                Some(0) => format!("Dead · {}", self.line(DotaLine::LevelScore)),
                Some(s) => format!("Back in {s}s · {}", self.line(DotaLine::LevelScore)),
                None => self.line(DotaLine::LevelScore),
            },
            album,
            duration: 0.0,
            position: 0.0,
            paused: self.paused,
        }
    }

    /// The match clock in words, empty while it does not run.
    pub fn clock_text(&self, now_ms: i64) -> String {
        if !self.in_play() || self.clock < 0 {
            return String::new();
        }
        let time = if self.paused {
            format!("Match clock {}, paused", crate::ui_main::clock(self.clock as f64))
        } else {
            format!("Match clock {}", crate::ui_main::clock((now_ms - self.start_ms) as f64 / 1000.0))
        };
        match self.line(DotaLine::TeamScore) {
            score if score.is_empty() => time,
            score => format!("{time} · {score}"),
        }
    }

    /// Stands in for a real match in the Settings preview.
    pub fn sample(now_ms: i64) -> Match {
        Match {
            match_id: String::new(),
            hero: "axe".into(),
            level: 12,
            kda: (3, 1, 5),
            farm: Farm { last_hits: 87, gpm: 512 },
            respawn: None,
            team_score: Some((24, 18)),
            team: "radiant".into(),
            state: "GAME_IN_PROGRESS".into(),
            win_team: "none".into(),
            clock: 754,
            paused: false,
            start_ms: now_ms - 754_000,
        }
    }
}

/// The card and the stand-in track (its key changes when the card should be sent again).
pub fn show(m: &Match, look: &DotaLook, now_ms: i64) -> (Track, Card) {
    let full = look.detail == Detail::Full;
    let lines = if full {
        // an empty line gives its place to the next, and the stage is not said twice
        let mut texts: Vec<String> = look.lines.iter().map(|&l| m.line(l)).filter(|t| !t.is_empty()).collect();
        // no countdown here: Discord limits how often a status may change
        if look.dead && m.in_play() && m.respawn.is_some() {
            match texts.last_mut() {
                Some(last) => *last = format!("Dead · {last}"),
                None => texts.push("Dead".into()),
            }
        }
        texts.dedup();
        texts.resize(3, String::new());
        [texts.remove(0), texts.remove(0), String::new()]
    } else {
        ["Dota 2".into(), String::new(), String::new()]
    };
    let (under, under_text) = match look.listen {
        // before a hero is picked the game's name reads better than "Playing Picking a hero"
        _ if !full || m.hero.is_empty() => (Under::App, "Dota 2".into()),
        Listen::First if !lines[0].is_empty() => (Under::First, lines[0].clone()),
        Listen::Second if !lines[1].is_empty() => (Under::Second, lines[1].clone()),
        _ => (Under::App, "Dota 2".into()),
    };
    // a negative clock (before the horn) and a paused match show no running time
    let running = m.in_play() && !m.paused && m.clock >= 0;
    let clock = if full && look.clock && running { Clock::From(m.start_ms) } else { Clock::Off };
    // only what is on the card counts as a change, so hidden numbers never cause an update
    let start = if clock == Clock::Off { 0 } else { m.start_ms };
    let track = Track {
        title: format!("dota:{}:{}:{}:{}", m.match_id, m.team, lines.join("|"), clock != Clock::Off),
        artist: String::new(),
        album: String::new(),
        duration: 0.0,
        position: (now_ms - start).max(0) as f64 / 1000.0, // so Shown's start lands on the match clock's zero, or stays put without a clock
        paused: false,
    };
    let button = full && settings::button_ok(&look.button_text, &look.button_url);
    let card = Card {
        lines,
        under,
        under_text,
        link: None,
        buttons: if button { vec![(look.button_text.clone(), look.button_url.clone())] } else { Vec::new() },
        // never empty: Discord fills a missing picture with a question mark
        large_image: Some(hero_image(if full && look.picture { &m.hero } else { "" })),
        paused: false,
        position: track.position,
        duration: 0.0,
        progress_bar: false,
        source: Service { name: "Dota 2".into(), video: false, icon: String::new() },
        own: Some(Own {
            app_id: APP_ID.into(),
            title: Some("Dota 2".into()),
            kind: Kind::Playing,
            large_text: if full { m.game_and_side() } else { "Dota 2".into() },
            small_image: None,
            small_text: String::new(),
            clock,
        }),
    };
    (track, card)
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
    let now = crate::manual::now_ms();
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

fn cfg_text(token: &str) -> String {
    format!(
        "\"Murmur\"\n{{\n  \"uri\" \"http://127.0.0.1:{PORT}/\"\n  \"timeout\" \"5.0\"\n  \"buffer\" \"0.1\"\n  \"throttle\" \"0.5\"\n  \"heartbeat\" \"5.0\"\n  \"data\"\n  {{\n    \"provider\" \"1\"\n    \"map\" \"1\"\n    \"player\" \"1\"\n    \"hero\" \"1\"\n  }}\n  \"auth\"\n  {{\n    \"token\" \"{token}\"\n  }}\n}}\n"
    )
}

/// Where the setup stands, for the Settings window.
#[derive(Debug, Clone, PartialEq)]
pub enum Cfg {
    NoFolder,       // the user has not chosen the game folder yet
    FolderGone,     // the chosen folder no longer holds Dota 2
    Missing,        // the folder is fine, the config has not been created
    Outdated,       // a config is there but differs, for example after a new token
    Ready,
    Failed(String), // the config could not be written
}

/// What the Dota 2 page can do.
#[derive(Debug, Clone)]
pub enum Msg {
    Browse,
    Picked(Option<PathBuf>), // None when the folder window was cancelled
    WriteConfig,
}

/// Dota 2's setup as last checked. Nothing is written until the user asks for it.
#[derive(Debug, Clone)]
pub struct Setup {
    pub cfg: Cfg,
    pub found: Option<PathBuf>,    // a Dota 2 folder Steam lists, offered until one is chosen
    pub bad_pick: Option<PathBuf>, // the last chosen folder, when it does not hold Dota 2
}

impl Setup {
    /// Checks the disk. Called when something may have changed, not on every redraw.
    pub fn check(dir: &str, token: &str) -> Setup {
        let found = if dir.is_empty() { steam_libraries().iter().find_map(|l| game_root(l)) } else { None };
        Setup { cfg: check_cfg(dir, token), found, bad_pick: None }
    }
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

static TOKEN: Mutex<String> = Mutex::new(String::new());
static PORT_ERROR: Mutex<bool> = Mutex::new(false);
static LAST_REPORT: Mutex<Option<Instant>> = Mutex::new(None);

pub fn reports() -> Reports {
    let since = LAST_REPORT.lock().unwrap_or_else(|e| e.into_inner()).map(|at| at.elapsed());
    Reports { since, port_taken: *PORT_ERROR.lock().unwrap_or_else(|e| e.into_inner()) }
}

/// Every Steam library: the default install, plus each folder its libraryfolders.vdf lists.
fn steam_libraries() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    let mut roots = vec![
        home.join("Library/Application Support/Steam"),
        home.join(".steam/steam"),
        home.join(".local/share/Steam"),
    ];
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        roots.extend(std::env::var_os(var).map(|p| PathBuf::from(p).join("Steam")));
    }
    let mut libraries = Vec::new();
    for root in roots.into_iter().filter(|r| r.join("steamapps").is_dir()) {
        let vdf = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        libraries.extend(libraries_in_vdf(&vdf));
        libraries.push(root);
    }
    libraries
}

/// The `"path"` lines of libraryfolders.vdf, where Windows backslashes are doubled.
pub fn libraries_in_vdf(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('"').collect();
            (parts.len() >= 4 && parts[1] == "path").then(|| PathBuf::from(parts[3].replace("\\\\", "\\")))
        })
        .collect()
}

/// The "dota 2 beta" folder for a folder the user picked: that folder, a Steam library that holds it,
/// or any folder inside the game.
pub fn game_root(picked: &Path) -> Option<PathBuf> {
    let below = ["dota 2 beta", "common/dota 2 beta", "steamapps/common/dota 2 beta"].map(|p| picked.join(p));
    picked
        .ancestors()
        .map(Path::to_path_buf)
        .chain(below)
        .find(|p| p.join("game/dota/cfg").is_dir())
        .map(|p| p.components().collect()) // one kind of slash, since the path is shown
}

/// Where Murmur's config goes inside the game folder.
pub fn cfg_path(root: &Path) -> PathBuf {
    root.join("game/dota/cfg/gamestate_integration").join(CFG_NAME).components().collect()
}

fn check_cfg(dir: &str, token: &str) -> Cfg {
    if dir.is_empty() {
        return Cfg::NoFolder;
    }
    let root = Path::new(dir);
    if !root.join("game/dota/cfg").is_dir() {
        return Cfg::FolderGone;
    }
    match std::fs::read_to_string(cfg_path(root)) {
        Ok(text) if text == cfg_text(token) => Cfg::Ready,
        Ok(_) => Cfg::Outdated,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Cfg::Missing,
        Err(_) => Cfg::Outdated, // there but unreadable: writing it again is the way out
    }
}

/// Creates or updates the config. Dota reads it at launch, so the game needs a restart afterwards.
pub fn write_cfg(dir: &str, token: &str) -> Cfg {
    let before = check_cfg(dir, token);
    if matches!(before, Cfg::NoFolder | Cfg::FolderGone | Cfg::Ready) {
        return before;
    }
    let path = cfg_path(Path::new(dir));
    let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, cfg_text(token)));
    match written {
        Ok(()) => {
            logs::push(&format!("Wrote Dota cfg {} (restart Dota 2 to load it)", path.display()));
            // earlier reports say nothing about the new file
            *LAST_REPORT.lock().unwrap_or_else(|e| e.into_inner()) = None;
            Cfg::Ready
        }
        Err(e) => {
            logs::push(&format!("Could not write the Dota cfg: {e}"));
            Cfg::Failed(e.to_string())
        }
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
    fn a_menu_report_counts_as_contact_only_with_the_right_token() {
        let menu = r#"{"auth":{"token":"t"},"provider":{}}"#;
        assert!(trusted(menu, "t"));
        assert!(!trusted(menu, "other") && !trusted(r#"{"auth":{"token":""}}"#, "") && !trusted("not json", "t"));
    }

    #[test]
    fn a_running_match_shows_hero_score_and_clock() {
        let m = parse(&report("GAME_IN_PROGRESS", 754, "npc_dota_hero_nevermore"), "t", NOW).unwrap();
        let (_, c) = show(&m, &DotaLook::default(), NOW);
        assert_eq!(c.lines, ["Shadow Fiend", "Lvl 12 · 3/1/5", ""]);
        assert!(c.large_image.unwrap().ends_with("/nevermore.png"));
        assert_eq!(c.own.unwrap().clock, Clock::From(NOW - 754_000));
    }

    #[test]
    fn hero_pick_and_pause_show_no_hero_or_clock() {
        let m = parse(&report("HERO_SELECTION", -30, ""), "t", NOW).unwrap();
        let (_, c) = show(&m, &DotaLook::default(), NOW);
        assert_eq!((c.lines[0].as_str(), c.lines[1].as_str()), ("Picking a hero", ""));
        assert_eq!((c.under, c.under_text.as_str()), (Under::App, "Dota 2"));
        assert!(c.large_image.as_deref() == Some(GAME_IMG) && c.own.unwrap().clock == Clock::Off);

        let mut m = parse(&report("GAME_IN_PROGRESS", 100, "npc_dota_hero_axe"), "t", NOW).unwrap();
        m.paused = true;
        assert_eq!(show(&m, &DotaLook::default(), NOW).1.own.unwrap().clock, Clock::Off);
    }

    #[test]
    fn the_look_shapes_the_card() {
        let m = parse(&report("GAME_IN_PROGRESS", 754, "npc_dota_hero_axe"), "t", NOW).unwrap();
        let look = DotaLook { lines: [DotaLine::Nothing, DotaLine::Score], clock: false, picture: false, button_text: "Profile".into(), button_url: "https://example.com".into(), ..Default::default() };
        let c = show(&m, &look, NOW).1;
        assert_eq!(c.lines, ["3/1/5", "", ""]);
        assert!(c.large_image.as_deref() == Some(GAME_IMG) && c.buttons.len() == 1 && c.own.as_ref().unwrap().clock == Clock::Off);
        let sent = serde_json::to_value(crate::discord::activity(&c, NOW)).unwrap();
        assert_eq!((sent["name"].as_str(), sent["details"].as_str()), (Some("Dota 2"), Some("3/1/5")));

        let private = show(&m, &DotaLook { detail: Detail::ServiceOnly, ..look }, NOW).1;
        let sent = serde_json::to_string(&crate::discord::activity(&private, NOW)).unwrap();
        for leak in ["Axe", "axe", "3/1/5", "Radiant", "example.com", "timestamps"] {
            assert!(!sent.contains(leak), "{leak} in {sent}");
        }
    }

    #[test]
    fn the_menu_and_a_lost_connection_have_their_own_words() {
        assert!(in_menu(r#"{"auth":{"token":"t"},"provider":{}}"#) && in_menu(r#"{"map":{}}"#));
        assert!(!in_menu(&report("GAME_IN_PROGRESS", 0, "")) && !in_menu(r#"{"map":{"name":"start"}}"#));
        let (track, c) = show(&Match::menu(), &DotaLook::default(), NOW);
        assert_eq!((c.lines[0].as_str(), c.lines[1].as_str(), c.under_text.as_str()), ("In the main menu", "", "Dota 2"));
        assert_eq!(c.large_image.as_deref(), Some(GAME_IMG));
        assert!(c.own.unwrap().clock == Clock::Off && NOW - (track.position * 1000.0) as i64 == 0);
        let m = parse(&report("DISCONNECT", 100, "npc_dota_hero_axe"), "t", NOW).unwrap();
        assert_eq!(m.line(DotaLine::LevelScore), "Disconnected");
    }

    #[test]
    fn death_team_score_and_farm_reach_the_card() {
        let mut v: Value = serde_json::from_str(&report("GAME_IN_PROGRESS", 754, "npc_dota_hero_axe")).unwrap();
        v["hero"]["alive"] = false.into();
        v["hero"]["respawn_seconds"] = 32.into();
        v["player"]["last_hits"] = 87.into();
        v["player"]["gpm"] = 512.into();
        assert_eq!(parse(&v.to_string(), "t", NOW).unwrap().line(DotaLine::TeamScore), "", "no score reported");
        v["map"]["radiant_score"] = 24.into();
        v["map"]["dire_score"] = 18.into();
        let mut m = parse(&v.to_string(), "t", NOW).unwrap();
        let line = |m: &Match, look: &DotaLook| show(m, look, NOW).1.lines[1].clone();
        assert_eq!(line(&m, &DotaLook::default()), "Dead · Lvl 12 · 3/1/5");
        assert_eq!(line(&m, &DotaLook { dead: false, ..Default::default() }), "Lvl 12 · 3/1/5");
        assert_eq!(m.track().artist, "Back in 32s · Lvl 12 · 3/1/5");
        let key = show(&m, &DotaLook::default(), NOW).0.key();
        m.respawn = Some(31);
        m.farm.gpm = 530;
        assert_eq!(show(&m, &DotaLook::default(), NOW).0.key(), key, "numbers not on the card send nothing");
        m.respawn = None;
        assert_eq!(m.line(DotaLine::TeamScore), "Radiant 24 – 18 Dire");
        assert_eq!(m.line(DotaLine::LastHitsGpm), "87 last hits · 530 GPM");
        assert_eq!(m.clock_text(NOW), "Match clock 12:34 · Radiant 24 – 18 Dire");
    }

    #[test]
    fn farm_moves_in_steps_and_restarts_with_a_match() {
        let (t0, mut shown) = (Instant::now(), None);
        let mut at = |id: &str, last_hits, secs| {
            let mut m = Match { match_id: id.into(), farm: Farm { last_hits, gpm: 0 }, ..Match::sample(NOW) };
            step_farm(&mut shown, &mut m, t0 + Duration::from_secs(secs));
            m.farm.last_hits
        };
        assert_eq!([at("1", 10, 0), at("1", 14, 5), at("1", 20, 15), at("2", 0, 16)], [10, 10, 20, 0]);
    }

    #[test]
    fn hero_and_score_share_a_line() {
        let mut m = parse(&report("GAME_IN_PROGRESS", 754, "npc_dota_hero_axe"), "t", NOW).unwrap();
        assert_eq!(m.line(DotaLine::HeroScore), "Axe - Lvl 12 · 3/1/5");
        m.hero.clear();
        m.state = "HERO_SELECTION".into();
        assert_eq!(m.line(DotaLine::HeroScore), "Picking a hero");
    }

    #[test]
    fn the_main_window_shows_the_match() {
        let mut m = parse(&report("GAME_IN_PROGRESS", 99, "npc_dota_hero_bounty_hunter"), "t", NOW).unwrap();
        let t = m.track();
        assert_eq!([t.title.as_str(), &t.artist, &t.album], ["Bounty Hunter", "Lvl 12 · 3/1/5", "Dota 2 · Radiant"]);
        assert_eq!(m.clock_text(NOW + 1_000), "Match clock 1:40");
        m.paused = true;
        assert_eq!(m.clock_text(NOW + 9_000), "Match clock 1:39, paused");
        m.clock = -20;
        assert_eq!(m.clock_text(NOW), "");
    }

    #[test]
    fn finds_every_library_listed_by_steam() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"E:\\\\SteamLibrary\"\n\t}\n}\n";
        assert_eq!(libraries_in_vdf(vdf), vec![PathBuf::from("C:\\Program Files (x86)\\Steam"), PathBuf::from("E:\\SteamLibrary")]);
    }

    /// A Steam library in the temp directory that holds an empty Dota 2, and the game folder in it.
    fn library(name: &str) -> (PathBuf, PathBuf) {
        let lib = std::env::temp_dir().join(format!("murmur-dota-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&lib);
        let root = lib.join("steamapps").join("common").join("dota 2 beta");
        std::fs::create_dir_all(root.join("game/dota/cfg")).unwrap();
        (lib, root)
    }

    #[test]
    fn a_pick_near_the_game_finds_its_folder() {
        let (lib, root) = library("pick");
        std::fs::create_dir_all(lib.join("steamapps/common/other game")).unwrap();
        for picked in [lib.clone(), lib.join("steamapps"), lib.join("steamapps/common"), root.clone(), root.join("game/dota")] {
            assert_eq!(game_root(&picked), Some(root.clone()), "{}", picked.display());
        }
        assert_eq!(game_root(&lib.join("steamapps/common/other game")), None, "a different game is not Dota 2");
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn the_config_is_written_only_when_asked_and_follows_the_token() {
        let (lib, root) = library("cfg");
        let dir = root.display().to_string();
        assert_eq!(write_cfg("", "t"), Cfg::NoFolder);
        assert_eq!(Setup::check(&dir, "t").cfg, Cfg::Missing);
        assert!(!cfg_path(&root).exists(), "checking writes nothing");
        assert_eq!(write_cfg(&dir, "t"), Cfg::Ready);
        assert_eq!(check_cfg(&dir, "t"), Cfg::Ready);
        assert_eq!(check_cfg(&dir, "new"), Cfg::Outdated);
        assert_eq!(write_cfg(&dir, "new"), Cfg::Ready);
        assert!(std::fs::read_to_string(cfg_path(&root)).unwrap().contains("\"new\""));
        std::fs::remove_dir_all(&lib).unwrap();
        assert_eq!(check_cfg(&dir, "new"), Cfg::FolderGone);
    }

    #[test]
    fn a_config_that_cannot_be_written_says_so() {
        let (lib, root) = library("blocked");
        std::fs::write(root.join("game/dota/cfg/gamestate_integration"), "a file where the folder should be").unwrap();
        assert!(matches!(write_cfg(&root.display().to_string(), "t"), Cfg::Failed(_)));
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn names_and_result() {
        assert_eq!(hero_name("shadow_fiend"), "Shadow Fiend");
        assert_eq!(hero_name("antimage"), "Anti-Mage");
        let mut m = parse(&report("POST_GAME", 2000, "npc_dota_hero_axe"), "t", NOW).unwrap();
        m.win_team = "radiant".into();
        assert_eq!(show(&m, &DotaLook::default(), NOW).1.lines[1], "Won");
    }
}
