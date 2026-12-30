//! Star Citizen's status, from the telemetry the game offers on this computer since Alpha 5.0.
//!
//! | Stage | Card |
//! | :-- | :-- |
//! | Main menu | In the main menu, only while no music or custom status shows |
//! | Loading | Loading in |
//! | Playing | What the player is doing, then the planet or moon, with the time played |
//!
//! The player switches Game Telemetry on in the game and pastes its passphrase on the Star Citizen page
//! in Settings (`page.rs`). Murmur only listens: it never sends the game an action.

mod options;
pub mod page;
mod telemetry;

pub use options::{ScEdit, ScLine, ScSource};
pub use telemetry::{Connection, configure, connection, live, start};

use crate::discord::link::APP_ID;
use crate::presence::manual::{Clock, Kind};
use crate::presence::{Card, Extras, Service, Under};
use crate::settings::{Detail, Settings};
use crate::sources::Track;
use telemetry::{Frame, GameState, Locomotion, Mode, Place, QuantumState, Role, VehicleKind};

pub const KEY: &str = "star-citizen";
pub const NAME: &str = "Star Citizen";

/// Whether the card may go to Discord. RSI's Developer Terms (section 5) keep telemetry on the player's device
/// unless they permit more, so it shows only in Murmur until they answer. Turn this on once they have agreed.
pub const DISCORD_ALLOWED: bool = false;

/// Murmur's own icon: RSI's terms do not license the game's artwork.
const ICON: &str = "https://raw.githubusercontent.com/ElZestia/murmur/main/packaging/icon.png";

/// What the player is doing, as far as a card can tell it.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    stage: GameState,
    activity: String,
    ship: String,
    area: String,  // "Yela, Stanton System"
    place: String, // "Orison, Stanton System"
    contract: Option<(u32, String)>, // its revision and text; the text comes only once for each revision
    start_ms: i64, // when the player got into the game
}

/// Whether this is a planet ("Stanton2") or a moon ("Stanton2c"). A station or outpost ("RR_HUR_L1",
/// "Stanton2_Orison") is not, and neither is anything unknown, so an exact place is never taken for one.
fn is_body(p: &Place) -> bool {
    let rest = p.id.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.len() < p.id.len() && after.len() < rest.len() && (after.is_empty() || (after.len() == 1 && after.as_bytes()[0].is_ascii_lowercase()))
}

/// A place and the system it is in, or the system alone when the place is only its star ("Stanton" in "Stanton System").
fn within(place: Option<&Place>, system: Option<&Place>) -> String {
    let system = system.map_or("", |p| &p.name);
    match place.map_or("", |p| &p.name) {
        name if system.starts_with(name) => system.into(),
        name => format!("{name}, {system}"),
    }
}

fn activity(frame: &Frame) -> String {
    let Some(actor) = frame.actor.as_ref().and_then(|a| a.state.as_ref()) else { return "Getting ready".into() };
    match actor.locomotion() {
        Locomotion::OnFoot => return "On foot".into(),
        Locomotion::Eva => return "On a spacewalk".into(),
        Locomotion::Seated | Locomotion::Unknown => {}
    }
    // the vehicle is only reported while it is powered and the player sits at its controls
    let Some(v) = frame.vehicle.as_ref().and_then(|v| v.state.as_ref()) else {
        return if actor.role() == Role::Gunner { "Manning a turret" } else { "Seated" }.into();
    };
    let ship = if v.name.is_empty() { "ship" } else { &v.name };
    if let Some(q) = v.quantum.as_ref().filter(|q| q.state() == QuantumState::Traveling) {
        // the destination can be an exact place, which only the Place line may tell
        return q.destination.as_ref().filter(|p| is_body(p)).map_or("In quantum travel".into(), |p| format!("In quantum travel to {}", p.name));
    }
    let landed = v.flight.as_ref().and_then(|f| f.state.as_ref()).is_some_and(|s| s.landed);
    let doing = match (actor.mode(), actor.role()) {
        (Mode::Mining, _) => "Mining in",
        (Mode::Salvage, _) => "Salvaging in",
        (Mode::Scanning, _) => "Scanning in",
        (Mode::Refuel, _) => "Refueling in",
        (_, Role::Gunner) => "Gunner on",
        (_, Role::Crew) => "Crew on",
        _ if matches!(v.kind(), VehicleKind::Ground | VehicleKind::Gravlev | VehicleKind::Boat) => "Driving",
        _ if landed => "Landed in",
        _ => "Flying",
    };
    format!("{doing} the {ship}")
}

impl Session {
    /// One frame from the game. `last` is the session before it, for what the game does not repeat.
    fn read(frame: Frame, last: Option<&Session>, now_ms: i64) -> Session {
        let stage = frame.game.as_ref().map_or(GameState::Unknown, |g| g.state());
        let playing = stage == GameState::Playing;
        let actor = frame.actor.as_ref().and_then(|a| a.state.as_ref()).filter(|_| playing);
        let hierarchy = actor.and_then(|a| a.location.as_ref()).map_or(&[][..], |l| &l.hierarchy);
        let system = hierarchy.first();
        let contract = actor.and_then(|a| a.contract.as_ref()).and_then(|c| match &c.details {
            Some(d) if d.total > 0 => Some((c.revision, format!("{} · {}/{}", d.title, d.done, d.total))),
            Some(d) => Some((c.revision, d.title.clone())),
            None => last.and_then(|l| l.contract.clone()).filter(|(revision, _)| *revision == c.revision),
        });
        Session {
            stage,
            activity: match stage {
                GameState::Playing => activity(&frame),
                GameState::Menu => "In the main menu".into(),
                GameState::Loading | GameState::Unknown => "Loading in".into(),
            },
            ship: frame.vehicle.and_then(|v| v.state).filter(|_| playing).map_or(String::new(), |v| v.name),
            area: within(hierarchy.iter().rfind(|p| is_body(p)), system),
            place: within(hierarchy.last(), system),
            contract,
            start_ms: last.filter(|l| playing && l.stage == GameState::Playing).map_or(now_ms, |l| l.start_ms),
        }
    }

    pub fn is_menu(&self) -> bool {
        self.stage == GameState::Menu
    }

    fn line(&self, line: ScLine) -> String {
        match line {
            ScLine::Activity => self.activity.clone(),
            ScLine::Ship => self.ship.clone(),
            ScLine::Area => self.area.clone(),
            ScLine::Place => self.place.clone(),
            ScLine::Contract => self.contract.as_ref().map_or(String::new(), |(_, text)| text.clone()),
            ScLine::Game => NAME.into(),
            ScLine::Nothing => String::new(),
        }
    }

    /// The session as the main window shows it, always in full: that window is only for the player.
    pub fn track(&self) -> Track {
        Track { title: self.activity.clone(), artist: self.place.clone(), album: NAME.into(), source: KEY, ..Default::default() }
    }

    /// The time played in words, empty outside the game.
    pub fn clock_text(&self, now_ms: i64) -> String {
        if self.stage != GameState::Playing {
            return String::new();
        }
        format!("Playing for {}", crate::ui::main_window::clock((now_ms - self.start_ms) as f64 / 1000.0))
    }

    /// Stands in for a real session in the Settings preview.
    pub fn sample(now_ms: i64) -> Session {
        Session {
            stage: GameState::Playing,
            activity: "Flying the RSI Constellation Taurus".into(),
            ship: "RSI Constellation Taurus".into(),
            area: "Daymar, Stanton System".into(),
            place: "Shubin Mining Facility, Stanton System".into(),
            contract: Some((1, "Local delivery · 3/5".into())),
            start_ms: now_ms - 754_000,
        }
    }
}

/// The card and the stand-in track (its key changes when the card should be sent again).
pub fn show(session: &Session, s: &Settings, now_ms: i64) -> (Track, Card) {
    let options = &s.star_citizen.options;
    let full = s.detail == Detail::Full;
    // an empty line gives its place to the next
    let mut texts: Vec<String> = if full { options.lines.iter().map(|&l| session.line(l)).filter(|t| !t.is_empty()).collect() } else { vec![NAME.into()] };
    texts.dedup();
    texts.resize(3, String::new());
    let lines: [String; 3] = std::array::from_fn(|i| std::mem::take(&mut texts[i]));
    let running = full && options.clock && session.stage == GameState::Playing;
    let start = if running { session.start_ms } else { 0 };
    let track = Track {
        title: format!("star-citizen:{}:{running}", lines.join("|")),
        position: (now_ms - start).max(0) as f64 / 1000.0, // so Shown's start lands on the session's, or stays put without a clock
        source: KEY,
        ..Default::default()
    };
    let card = Card {
        lines,
        under: Under::App,
        under_text: NAME.into(),
        link: None,
        buttons: Vec::new(),
        large_image: Some(ICON.into()),
        paused: false,
        position: track.position,
        duration: 0.0,
        progress_bar: false,
        source: Service { name: NAME.into(), video: false, icon: String::new() },
        extras: Some(Extras {
            app_id: APP_ID.into(),
            title: Some(NAME.into()),
            kind: Kind::Playing,
            large_text: NAME.into(),
            small_image: None,
            small_text: String::new(),
            clock: if running { Clock::From(session.start_ms) } else { Clock::Off },
        }),
    };
    (track, card)
}

#[cfg(test)]
mod tests {
    use super::telemetry::{ActorFrame, ActorState, Contract, Flight, FlightState, GameFrame, Location, Quantum, VehicleFrame, VehicleState};
    use super::*;
    use prost::Message;

    const NOW: i64 = 1_800_000_000_000;

    /// An invented frame encoded with RSI's own schema (5.0.4): mining on Yela, with a balance, a handle, a CrimeStat
    /// and an objective that Murmur must not read.
    const OFFICIAL: &str = "0a0208071a30122e0a0f4d4953432050726f73706563746f72120f4d4953435f50726f73706563746f72200142040a0208016a02080232dc0112d9010803100120b2f2192807328c010a240a125374616e746f6e536f6c617253797374656d120e5374616e746f6e2053797374656d0a160a0b5374616e746f6e5374617212075374616e746f6e0a140a085374616e746f6e32120843727573616465720a110a095374616e746f6e3263120459656c610a230a115374616e746f6e32635f4f7574706f7374120e48696464656e204f7574706f73743a2e0804122a120c4f72652064656c697665727922160a14476f20746f2048696464656e204f7574706f73742801300240034a0c53656372657448616e646c654a0e08031a0a53435f44656661756c74";

    fn official() -> Frame {
        let bytes: Vec<u8> = (0..OFFICIAL.len()).step_by(2).map(|i| u8::from_str_radix(&OFFICIAL[i..i + 2], 16).unwrap()).collect();
        Frame::decode(&bytes[..]).unwrap()
    }

    fn place(id: &str, name: &str) -> Place {
        Place { id: id.into(), name: name.into() }
    }

    fn playing(actor: ActorState, vehicle: Option<VehicleState>) -> Frame {
        Frame { vehicle: vehicle.map(|v| VehicleFrame { state: Some(v) }), actor: Some(ActorFrame { state: Some(actor) }), game: Some(GameFrame { state: GameState::Playing as i32 }) }
    }

    fn ship(landed: bool, quantum: Option<Quantum>) -> Option<VehicleState> {
        Some(VehicleState { name: "Anvil F8C Lightning".into(), kind: VehicleKind::Spaceship as i32, flight: Some(Flight { state: Some(FlightState { landed }) }), quantum })
    }

    fn seated(role: Role) -> ActorState {
        ActorState { locomotion: Locomotion::Seated as i32, role: role as i32, ..Default::default() }
    }

    fn with_lines(lines: [ScLine; 2]) -> Settings {
        let mut s = Settings::default();
        s.star_citizen.options.lines = lines;
        s
    }

    #[test]
    fn a_frame_in_the_games_own_format_becomes_the_card() {
        let session = Session::read(official(), None, NOW);
        let card = show(&session, &Settings::default(), NOW).1;
        assert_eq!(card.lines, ["Mining in the MISC Prospector", "Yela, Stanton System", ""]);
        assert_eq!(session.line(ScLine::Contract), "Ore delivery · 1/2");
        let sent = serde_json::to_value(crate::discord::activity(&card, NOW)).unwrap();
        assert_eq!((sent["name"].as_str(), sent["state"].as_str()), (Some("Star Citizen"), Some("Yela, Stanton System")));
        assert_eq!(sent["timestamps"]["start"], NOW);
        for leak in ["Hidden Outpost", "SecretHandle", "424242"] {
            assert!(!sent.to_string().contains(leak), "{leak} in {sent}");
        }
    }

    #[test]
    fn only_a_planet_or_moon_counts_as_the_area() {
        for id in ["Stanton2", "Stanton2c", "Pyro5"] {
            assert!(is_body(&place(id, "")), "{id}");
        }
        for id in ["", "2", "StantonStar", "StantonSolarSystem", "RR_HUR_L1", "Stanton2_Orison", "Race_TimeTrial_Stanton2c_AsteroidCluster", "Stanton2cd", "Stanton2C"] {
            assert!(!is_body(&place(id, "")), "{id}");
        }
        let at = |places: &[(&str, &str)]| {
            let location = Some(Location { hierarchy: places.iter().map(|(id, name)| place(id, name)).collect() });
            let session = Session::read(playing(ActorState { location, ..Default::default() }, None), None, NOW);
            (session.area, session.place)
        };
        let (system, star) = (("StantonSolarSystem", "Stanton System"), ("StantonStar", "Stanton"));
        assert_eq!(at(&[system, star, ("RR_HUR_L1", "HUR-L1 Green Glade Station")]), ("Stanton System".into(), "HUR-L1 Green Glade Station, Stanton System".into()));
        for open_space in [&[system][..], &[system, star]] {
            assert_eq!(at(open_space), ("Stanton System".into(), "Stanton System".into()));
        }
        assert_eq!(at(&[]), (String::new(), String::new()));
    }

    #[test]
    fn the_first_line_follows_what_the_player_does() {
        let doing = |actor, vehicle| Session::read(playing(actor, vehicle), None, NOW).activity;
        let on = |l: Locomotion| ActorState { locomotion: l as i32, ..Default::default() };
        assert_eq!(doing(on(Locomotion::OnFoot), None), "On foot");
        assert_eq!(doing(on(Locomotion::Eva), None), "On a spacewalk");
        assert_eq!(doing(seated(Role::Unknown), None), "Seated");
        assert_eq!(doing(seated(Role::Gunner), None), "Manning a turret");
        assert_eq!(doing(seated(Role::Pilot), ship(false, None)), "Flying the Anvil F8C Lightning");
        assert_eq!(doing(seated(Role::Pilot), ship(true, None)), "Landed in the Anvil F8C Lightning");
        assert_eq!(doing(seated(Role::Crew), ship(false, None)), "Crew on the Anvil F8C Lightning");
        let rover = VehicleState { name: "Tumbril Cyclone".into(), kind: VehicleKind::Ground as i32, ..Default::default() };
        assert_eq!(doing(seated(Role::Pilot), Some(rover)), "Driving the Tumbril Cyclone");
        // a value from a newer game version reads as the default
        assert_eq!(doing(ActorState { mode: Some(99), ..seated(Role::Pilot) }, ship(false, None)), "Flying the Anvil F8C Lightning");
    }

    #[test]
    fn quantum_travel_names_a_planet_but_never_an_exact_place() {
        let to = |destination| {
            let quantum = Some(Quantum { state: QuantumState::Traveling as i32, destination });
            Session::read(playing(seated(Role::Pilot), ship(false, quantum)), None, NOW).activity
        };
        assert_eq!(to(Some(place("Stanton2c", "Yela"))), "In quantum travel to Yela");
        assert_eq!(to(Some(place("RR_HUR_L3", "HUR-L3 Thundering Express Station"))), "In quantum travel");
        assert_eq!(to(None), "In quantum travel");
    }

    #[test]
    fn the_time_and_the_contract_carry_over_between_frames() {
        let first = Session::read(official(), None, NOW);
        let contract = |revision| playing(ActorState { contract: Some(Contract { revision, details: None }), ..Default::default() }, None);
        let next = Session::read(contract(4), Some(&first), NOW + 5_000);
        assert_eq!((next.line(ScLine::Contract).as_str(), next.start_ms), ("Ore delivery · 1/2", NOW));
        assert_eq!(Session::read(contract(5), Some(&next), NOW).line(ScLine::Contract), "", "the old text does not describe a new revision");
        let menu = Session::read(Frame { game: Some(GameFrame { state: GameState::Menu as i32 }), ..official() }, Some(&next), NOW);
        assert!(menu.is_menu() && menu.clock_text(NOW).is_empty() && menu.area.is_empty() && menu.ship.is_empty());
        assert_eq!(show(&menu, &Settings::default(), NOW).1.lines, ["In the main menu", "", ""]);
        assert_eq!(Session::read(official(), Some(&menu), NOW + 9_000).start_ms, NOW + 9_000, "a new visit counts from zero");
    }

    #[test]
    fn the_options_shape_the_card() {
        let session = Session::sample(NOW);
        let mut s = with_lines([ScLine::Nothing, ScLine::Place]);
        s.star_citizen.options.clock = false;
        let (track, card) = show(&session, &s, NOW);
        assert_eq!(card.lines, ["Shubin Mining Facility, Stanton System", "", ""]);
        assert_eq!((card.extras.unwrap().clock, NOW - (track.position * 1000.0) as i64), (Clock::Off, 0));
        assert_eq!(track.key(), show(&session, &s, NOW + 60_000).0.key(), "time alone sends nothing");

        s.detail = Detail::ServiceOnly;
        let sent = serde_json::to_string(&crate::discord::activity(&show(&session, &s, NOW).1, NOW)).unwrap();
        for leak in ["Shubin", "Stanton", "Constellation", "timestamps"] {
            assert!(!sent.contains(leak), "{leak} in {sent}");
        }
    }
}
