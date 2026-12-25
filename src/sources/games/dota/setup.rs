//! Finding the game folder and writing the config that makes Dota 2 report to Murmur.

use super::receiver::{self, PORT};
use crate::logs;
use std::path::{Path, PathBuf};

const CFG_NAME: &str = "gamestate_integration_murmur.cfg";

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
            receiver::forget_last_report();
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
}
