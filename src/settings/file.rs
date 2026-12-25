//! The settings file: where it is, reading older versions of it, and writing it safely.

use super::Settings;
use crate::sources::games::dota;
use std::path::{Path, PathBuf};

/// Settings file: ~/Library/Application Support on macOS, ~/.config elsewhere, %APPDATA% on Windows.
/// The portable build keeps it beside the exe instead.
pub fn default_path() -> Option<PathBuf> {
    if cfg!(feature = "portable") {
        return Some(portable_path(&std::env::current_exe().ok()?));
    }
    let dir = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        home.join(if cfg!(target_os = "macos") { "Library/Application Support" } else { ".config" })
    };
    // shortcut: moves the pre-rename folder once; delete this after a few releases.
    let old = dir.join("now-playing-presence");
    if old.exists() && !dir.join("murmur").exists() {
        let _ = std::fs::rename(&old, dir.join("murmur"));
    }
    Some(dir.join("murmur").join("settings.json"))
}

/// Named after Murmur, because a portable exe may sit in a folder with other files, such as Downloads.
pub(super) fn portable_path(exe: &Path) -> PathBuf {
    exe.with_file_name("murmur-settings.json")
}

/// Moves `own_looks`, `dota_look` and `dota_dir` into `sources`. Dota 2 keeps the status it had.
/// shortcut: only builds from before `sources` wrote these; delete this after a few releases.
fn migrate(v: &mut serde_json::Value) {
    let Some(file) = v.as_object_mut() else { return };
    let (looks, look, dir) = (file.remove("own_looks"), file.remove("dota_look"), file.remove("dota_dir"));
    if file.contains_key("sources") || (looks.is_none() && look.is_none() && dir.is_none()) {
        return;
    }
    let mut sources = serde_json::Map::new();
    for (key, old) in looks.as_ref().and_then(|l| l.as_object()).into_iter().flatten() {
        sources.insert(key.clone(), serde_json::json!({ "override_global": old["on"], "options": old["look"] }));
    }
    let mut entry = serde_json::json!({ "override_global": look.is_some(), "dir": dir.unwrap_or_else(|| "".into()) });
    if let Some(look) = look {
        entry["options"] = look;
    }
    sources.insert(dota::KEY.into(), entry);
    file.insert("sources".into(), sources.into());
}

/// Missing, unreadable or damaged files give the defaults, so the app always starts.
pub fn load(path: &Path) -> Settings {
    let read = || {
        let mut v = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        migrate(&mut v);
        serde_json::from_value(v).ok()
    };
    read().unwrap_or_default()
}

/// Writes a temp file and renames it over the old one, so a crash never leaves half a file.
pub fn save(path: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}
