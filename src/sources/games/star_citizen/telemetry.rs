//! The connection to the game's local telemetry service, and the latest thing it said.
//!
//! The messages list only what a card can use. The balance, handle, CrimeStat and shard are left out
//! on purpose, so they are never even read. Field numbers follow RSI's Telemetry API reference (5.0.4).

use super::{KEY, Session};
use crate::logs;
use crate::presence::manual::now_ms;
use crate::settings::Settings;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use tonic::codegen::http::uri::PathAndQuery;
use tonic::metadata::{Ascii, MetadataValue};
use tonic::transport::Endpoint;
use tonic::{Code, Request, Status};

/// shortcut: the game's default port; a player who changed `grpc.client.server.port` needs a setting here.
const ADDRESS: &str = "http://127.0.0.1:2942";
const STREAM: &str = "/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream";
const RETRY: Duration = Duration::from_secs(5);
/// The game refuses everyone for a while after wrong passphrases, so typing one must not try every letter.
const TYPING: Duration = Duration::from_secs(1);
/// The game sends 20 frames a second; silence for this long means it hangs or is gone.
const SILENCE: Duration = Duration::from_secs(20);

#[derive(Clone, PartialEq, prost::Message)]
pub struct Frame {
    #[prost(message, optional, tag = "3")]
    pub vehicle: Option<VehicleFrame>,
    #[prost(message, optional, tag = "6")]
    pub actor: Option<ActorFrame>,
    #[prost(message, optional, tag = "9")]
    pub game: Option<GameFrame>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct VehicleFrame {
    #[prost(message, optional, tag = "2")]
    pub state: Option<VehicleState>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct VehicleState {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(enumeration = "VehicleKind", tag = "4")]
    pub kind: i32,
    #[prost(message, optional, tag = "8")]
    pub flight: Option<Flight>,
    #[prost(message, optional, tag = "13")]
    pub quantum: Option<Quantum>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Flight {
    #[prost(message, optional, tag = "1")]
    pub state: Option<FlightState>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct FlightState {
    #[prost(bool, tag = "1")]
    pub landed: bool,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Quantum {
    #[prost(enumeration = "QuantumState", tag = "1")]
    pub state: i32,
    #[prost(message, optional, tag = "4")]
    pub destination: Option<Place>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct ActorFrame {
    #[prost(message, optional, tag = "2")]
    pub state: Option<ActorState>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct ActorState {
    #[prost(enumeration = "Locomotion", tag = "1")]
    pub locomotion: i32,
    #[prost(enumeration = "Role", tag = "2")]
    pub role: i32,
    #[prost(enumeration = "Mode", optional, tag = "5")]
    pub mode: Option<i32>,
    #[prost(message, optional, tag = "6")]
    pub location: Option<Location>,
    #[prost(message, optional, tag = "7")]
    pub contract: Option<Contract>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Location {
    /// The system first, then its star, the planet, the moon and the place itself, as far as they apply.
    #[prost(message, repeated, tag = "1")]
    pub hierarchy: Vec<Place>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Place {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub name: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Contract {
    #[prost(uint32, tag = "1")]
    pub revision: u32,
    /// Sent once for each revision, so it has to be kept until the revision changes.
    #[prost(message, optional, tag = "2")]
    pub details: Option<ContractDetails>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct ContractDetails {
    #[prost(string, tag = "2")]
    pub title: String,
    #[prost(uint32, tag = "5")]
    pub done: u32,
    #[prost(uint32, tag = "6")]
    pub total: u32,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct GameFrame {
    #[prost(enumeration = "GameState", tag = "1")]
    pub state: i32,
}

// Each enum lists the values Murmur tells apart. Any other reads as the default.

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum VehicleKind {
    Unknown = 0,
    Spaceship = 1,
    Ground = 2,
    Gravlev = 3,
    Boat = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum QuantumState {
    Unknown = 0,
    Traveling = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum Locomotion {
    Unknown = 0,
    OnFoot = 1,
    Eva = 2,
    Seated = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum Role {
    Unknown = 0,
    Pilot = 1,
    Gunner = 2,
    Crew = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum Mode {
    Unknown = 0,
    Scanning = 6,
    Mining = 7,
    Refuel = 9,
    Salvage = 11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, prost::Enumeration)]
#[repr(i32)]
pub enum GameState {
    Unknown = 0,
    Menu = 1,
    Loading = 2,
    Playing = 3,
}

/// Where the connection stands, for the Settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Off, // switched off, or no passphrase yet
    Waiting,
    Connected,
    Refused, // the game did not take the passphrase; only a new one is worth trying
}

#[derive(Clone, Default, PartialEq)]
struct Config {
    on: bool,
    passphrase: String,
}

static CONFIG: LazyLock<watch::Sender<Config>> = LazyLock::new(|| watch::channel(Config::default()).0);
static CONNECTION: Mutex<Connection> = Mutex::new(Connection::Off);
static LATEST: Mutex<Option<Session>> = Mutex::new(None);

/// The session on now; `None` while the game is not connected.
pub fn live() -> Option<Session> {
    LATEST.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn connection() -> Connection {
    *CONNECTION.lock().unwrap_or_else(|e| e.into_inner())
}

/// Takes the switch and passphrase from the settings. A change drops the connection and starts over.
pub fn configure(s: &Settings) {
    let next = Config { on: s.shows(KEY), passphrase: s.star_citizen.passphrase.trim().into() };
    CONFIG.send_if_modified(|c| {
        let changed = *c != next;
        *c = next;
        changed
    });
}

/// Starts following the game on a thread of its own.
pub fn start() {
    std::thread::spawn(|| match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt.block_on(run(CONFIG.subscribe(), ADDRESS)),
        Err(e) => logs::push(&format!("Star Citizen connection not started: {e}")),
    });
}

fn set_connection(next: Connection) {
    if next != Connection::Connected {
        *LATEST.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    let mut now = CONNECTION.lock().unwrap_or_else(|e| e.into_inner());
    if *now != next {
        logs::push(match next {
            Connection::Off => "Star Citizen: off",
            Connection::Waiting => "Star Citizen: waiting for the game",
            Connection::Connected => "Star Citizen: connected",
            Connection::Refused => "Star Citizen: the game refused the passphrase (paste the current one in Settings > Sources > Star Citizen)",
        });
        *now = next;
    }
}

async fn run(mut config: watch::Receiver<Config>, address: &'static str) {
    loop {
        let Config { on, passphrase } = config.borrow_and_update().clone();
        if !on || passphrase.is_empty() {
            set_connection(Connection::Off);
            if config.changed().await.is_err() {
                return;
            }
            continue;
        }
        set_connection(Connection::Waiting);
        // a change to the settings ends whatever this is doing and starts over with the new ones
        tokio::select! {
            changed = config.changed() => if changed.is_err() { return },
            () = keep_following(address, &passphrase) => {
                set_connection(Connection::Refused);
                if config.changed().await.is_err() {
                    return;
                }
            }
        }
    }
}

/// Follows the game, again and again, until it refuses the passphrase.
async fn keep_following(address: &'static str, passphrase: &str) {
    tokio::time::sleep(TYPING).await;
    // text that cannot go in a header cannot be the game's passphrase either
    let Ok(auth) = format!("Bearer {passphrase}").parse::<MetadataValue<Ascii>>() else { return };
    loop {
        if follow(address, auth.clone()).await.is_err_and(|e| e.code() == Code::Unauthenticated) {
            return;
        }
        set_connection(Connection::Waiting);
        tokio::time::sleep(RETRY).await;
    }
}

/// One connection, until it ends. The reason is only worth telling apart when it is the passphrase.
async fn follow(address: &'static str, auth: MetadataValue<Ascii>) -> Result<(), Status> {
    let unreachable = |e: tonic::transport::Error| Status::unavailable(e.to_string());
    let channel = Endpoint::from_static(address).connect_timeout(RETRY).connect().await.map_err(unreachable)?;
    let mut client = tonic::client::Grpc::new(channel);
    client.ready().await.map_err(unreachable)?;
    let mut request = Request::new(());
    request.metadata_mut().insert("authorization", auth);
    let codec = tonic_prost::ProstCodec::<(), Frame>::default();
    let silent = |_| Status::deadline_exceeded("no frames");
    let mut frames = tokio::time::timeout(SILENCE, client.server_streaming(request, PathAndQuery::from_static(STREAM), codec)).await.map_err(silent)??.into_inner();
    let mut last: Option<Session> = None;
    while let Some(frame) = tokio::time::timeout(SILENCE, frames.message()).await.map_err(silent)?? {
        let session = Session::read(frame, last.as_ref(), now_ms());
        if last.as_ref() != Some(&session) {
            *LATEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(session.clone());
            set_connection(Connection::Connected);
            last = Some(session);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the real connection against a server that speaks the game's protocol, such as the mock in RSI's SDK.
    /// `MURMUR_SC_ADDRESS` is its address and `MURMUR_SC_PASSPHRASE` its passphrase.
    #[test]
    #[ignore = "needs Star Citizen or RSI's mock server"]
    fn live_telemetry() {
        let var = |name| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let address: &'static str = var("MURMUR_SC_ADDRESS").leak();
        let mut s = Settings::default();
        s.star_citizen.on = true;
        s.star_citizen.passphrase = "wrong".into();
        configure(&s);
        std::thread::spawn(move || tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(run(CONFIG.subscribe(), address)));
        let wait = |want: Connection| {
            for _ in 0..150 {
                if connection() == want {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            panic!("still {:?}, not {want:?}", connection());
        };
        wait(Connection::Refused);
        assert!(live().is_none());

        s.star_citizen.passphrase = format!(" {} ", var("MURMUR_SC_PASSPHRASE")); // as pasted
        configure(&s);
        wait(Connection::Connected);
        let mut last = Vec::new();
        for _ in 0..1500 {
            let Some(session) = live() else { break };
            let lines = super::super::show(&session, &s, now_ms()).1.lines.to_vec();
            if lines != last {
                println!("{lines:?}  main window: {:?}", session.track().artist);
                last = lines;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        s.star_citizen.on = false;
        configure(&s);
        wait(Connection::Off);
        assert!(live().is_none(), "nothing is kept once it is off");
    }
}
