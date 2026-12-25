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
//! music and custom statuses. The setup steps are on the Dota 2 page in Settings (`page.rs`).

mod options;
pub mod page;
mod receiver;
mod setup;

pub use options::{DotaEdit, DotaLine, DotaOptions, DotaSource};
pub use receiver::{PORT, Reports, live, reports, set_token, start};
pub use setup::{Cfg, Msg, Setup, cfg_path, game_root, write_cfg};

use crate::discord::link::APP_ID;
use crate::presence::manual::{Clock, Kind};
use crate::presence::{Card, Extras, Service, Under};
use crate::settings::{self, Detail, Listen};
use crate::sources::Track;
use serde_json::Value;

pub const KEY: &str = "dota2";
pub const NAME: &str = "Dota 2";

/// Stands in for Dota's own state names while no match is loaded.
const MENU: &str = "MENU";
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
            source: KEY,
        }
    }

    /// The match clock in words, empty while it does not run.
    pub fn clock_text(&self, now_ms: i64) -> String {
        if !self.in_play() || self.clock < 0 {
            return String::new();
        }
        let time = if self.paused {
            format!("Match clock {}, paused", crate::ui::main_window::clock(self.clock as f64))
        } else {
            format!("Match clock {}", crate::ui::main_window::clock((now_ms - self.start_ms) as f64 / 1000.0))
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
pub fn show(m: &Match, options: &DotaOptions, now_ms: i64) -> (Track, Card) {
    let full = options.detail == Detail::Full;
    let lines = if full {
        // an empty line gives its place to the next, and the stage is not said twice
        let mut texts: Vec<String> = options.lines.iter().map(|&l| m.line(l)).filter(|t| !t.is_empty()).collect();
        // no countdown here: Discord limits how often a status may change
        if options.dead && m.in_play() && m.respawn.is_some() {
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
    let (under, under_text) = match options.listen {
        // before a hero is picked the game's name reads better than "Playing Picking a hero"
        _ if !full || m.hero.is_empty() => (Under::App, "Dota 2".into()),
        Listen::First if !lines[0].is_empty() => (Under::First, lines[0].clone()),
        Listen::Second if !lines[1].is_empty() => (Under::Second, lines[1].clone()),
        _ => (Under::App, "Dota 2".into()),
    };
    // a negative clock (before the horn) and a paused match show no running time
    let running = m.in_play() && !m.paused && m.clock >= 0;
    let clock = if full && options.clock && running { Clock::From(m.start_ms) } else { Clock::Off };
    // only what is on the card counts as a change, so hidden numbers never cause an update
    let start = if clock == Clock::Off { 0 } else { m.start_ms };
    let track = Track {
        title: format!("dota:{}:{}:{}:{}", m.match_id, m.team, lines.join("|"), clock != Clock::Off),
        artist: String::new(),
        album: String::new(),
        duration: 0.0,
        position: (now_ms - start).max(0) as f64 / 1000.0, // so Shown's start lands on the match clock's zero, or stays put without a clock
        paused: false,
        source: KEY,
    };
    let button = full && settings::button_ok(&options.button_text, &options.button_url);
    let card = Card {
        lines,
        under,
        under_text,
        link: None,
        buttons: if button { vec![(options.button_text.clone(), options.button_url.clone())] } else { Vec::new() },
        // never empty: Discord fills a missing picture with a question mark
        large_image: Some(hero_image(if full && options.picture { &m.hero } else { "" })),
        paused: false,
        position: track.position,
        duration: 0.0,
        progress_bar: false,
        source: Service { name: "Dota 2".into(), video: false, icon: String::new() },
        extras: Some(Extras {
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

#[cfg(test)]
mod tests {
    use super::receiver::in_menu;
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
        let (_, c) = show(&m, &DotaOptions::default(), NOW);
        assert_eq!(c.lines, ["Shadow Fiend", "Lvl 12 · 3/1/5", ""]);
        assert!(c.large_image.unwrap().ends_with("/nevermore.png"));
        assert_eq!(c.extras.unwrap().clock, Clock::From(NOW - 754_000));
    }

    #[test]
    fn hero_pick_and_pause_show_no_hero_or_clock() {
        let m = parse(&report("HERO_SELECTION", -30, ""), "t", NOW).unwrap();
        let (_, c) = show(&m, &DotaOptions::default(), NOW);
        assert_eq!((c.lines[0].as_str(), c.lines[1].as_str()), ("Picking a hero", ""));
        assert_eq!((c.under, c.under_text.as_str()), (Under::App, "Dota 2"));
        assert!(c.large_image.as_deref() == Some(GAME_IMG) && c.extras.unwrap().clock == Clock::Off);

        let mut m = parse(&report("GAME_IN_PROGRESS", 100, "npc_dota_hero_axe"), "t", NOW).unwrap();
        m.paused = true;
        assert_eq!(show(&m, &DotaOptions::default(), NOW).1.extras.unwrap().clock, Clock::Off);
    }

    #[test]
    fn the_options_shape_the_card() {
        let m = parse(&report("GAME_IN_PROGRESS", 754, "npc_dota_hero_axe"), "t", NOW).unwrap();
        let options = DotaOptions { lines: [DotaLine::Nothing, DotaLine::Score], clock: false, picture: false, button_text: "Profile".into(), button_url: "https://example.com".into(), ..Default::default() };
        let c = show(&m, &options, NOW).1;
        assert_eq!(c.lines, ["3/1/5", "", ""]);
        assert!(c.large_image.as_deref() == Some(GAME_IMG) && c.buttons.len() == 1 && c.extras.as_ref().unwrap().clock == Clock::Off);
        let sent = serde_json::to_value(crate::discord::activity(&c, NOW)).unwrap();
        assert_eq!((sent["name"].as_str(), sent["details"].as_str()), (Some("Dota 2"), Some("3/1/5")));

        let private = show(&m, &DotaOptions { detail: Detail::ServiceOnly, ..options }, NOW).1;
        let sent = serde_json::to_string(&crate::discord::activity(&private, NOW)).unwrap();
        for leak in ["Axe", "axe", "3/1/5", "Radiant", "example.com", "timestamps"] {
            assert!(!sent.contains(leak), "{leak} in {sent}");
        }
    }

    #[test]
    fn the_menu_and_a_lost_connection_have_their_own_words() {
        assert!(in_menu(r#"{"auth":{"token":"t"},"provider":{}}"#) && in_menu(r#"{"map":{}}"#));
        assert!(!in_menu(&report("GAME_IN_PROGRESS", 0, "")) && !in_menu(r#"{"map":{"name":"start"}}"#));
        let (track, c) = show(&Match::menu(), &DotaOptions::default(), NOW);
        assert_eq!((c.lines[0].as_str(), c.lines[1].as_str(), c.under_text.as_str()), ("In the main menu", "", "Dota 2"));
        assert_eq!(c.large_image.as_deref(), Some(GAME_IMG));
        assert!(c.extras.unwrap().clock == Clock::Off && NOW - (track.position * 1000.0) as i64 == 0);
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
        let line = |m: &Match, options: &DotaOptions| show(m, options, NOW).1.lines[1].clone();
        assert_eq!(line(&m, &DotaOptions::default()), "Dead · Lvl 12 · 3/1/5");
        assert_eq!(line(&m, &DotaOptions { dead: false, ..Default::default() }), "Lvl 12 · 3/1/5");
        assert_eq!(m.track().artist, "Back in 32s · Lvl 12 · 3/1/5");
        let key = show(&m, &DotaOptions::default(), NOW).0.key();
        m.respawn = Some(31);
        m.farm.gpm = 530;
        assert_eq!(show(&m, &DotaOptions::default(), NOW).0.key(), key, "numbers not on the card send nothing");
        m.respawn = None;
        assert_eq!(m.line(DotaLine::TeamScore), "Radiant 24 – 18 Dire");
        assert_eq!(m.line(DotaLine::LastHitsGpm), "87 last hits · 530 GPM");
        assert_eq!(m.clock_text(NOW), "Match clock 12:34 · Radiant 24 – 18 Dire");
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
    fn names_and_result() {
        assert_eq!(hero_name("shadow_fiend"), "Shadow Fiend");
        assert_eq!(hero_name("antimage"), "Anti-Mage");
        let mut m = parse(&report("POST_GAME", 2000, "npc_dota_hero_axe"), "t", NOW).unwrap();
        m.win_team = "radiant".into();
        assert_eq!(show(&m, &DotaOptions::default(), NOW).1.lines[1], "Won");
    }
}
