//! Asks Music through AppleScript.

use super::KEY;
use crate::sources::Track;

pub fn now_playing() -> Option<Track> {
    // `is running` guard: a bare `tell application` would launch Music
    const SCRIPT: &str = r#"
if application "Music" is running then
  tell application "Music"
    set s to player state
    if s is playing or s is paused then
      set t to current track
      set stateName to "playing"
      if s is paused then set stateName to "paused"
      return name of t & tab & artist of t & tab & album of t & tab & (duration of t) & tab & player position & tab & stateName
    end if
  end tell
end if
return ""
"#;
    let out = std::process::Command::new("osascript").args(["-e", SCRIPT]).output().ok()?;
    parse(&String::from_utf8(out.stdout).ok()?)
}

fn parse(s: &str) -> Option<Track> {
    let p: Vec<&str> = s.trim_end_matches(['\n', '\r']).split('\t').collect();
    if p.len() != 6 {
        return None;
    }
    // AppleScript prints reals with the user's locale, e.g. "212,5"
    let num = |x: &str| x.trim().replace(',', ".").parse::<f64>().ok();
    let paused = match p[5] {
        "paused" => true,
        "playing" => false,
        _ => return None,
    };
    Some(Track {
        title: p[0].into(),
        artist: p[1].into(),
        album: p[2].into(),
        duration: num(p[3])?,
        position: num(p[4])?,
        paused,
        source: KEY,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_applescript_output() {
        let t = parse("Song\tArtist\tAlbum\t212,5\t10.25\tplaying\n").unwrap();
        assert_eq!((t.duration, t.position), (212.5, 10.25));
        assert!(!t.paused);
        assert!(parse("").is_none());
        assert!(parse("Song\tArtist\tAlbum\tx\t1\tplaying").is_none());
    }

    #[test]
    fn parses_paused_state() {
        assert!(parse("Song\tArtist\tAlbum\t212,5\t10.25\tpaused\n").unwrap().paused);
        assert!(parse("Song\tArtist\tAlbum\t212,5\t10.25\tstopped\n").is_none());
        assert!(parse("Song\tArtist\tAlbum\t212,5\t10.25\n").is_none()); // old 5-column format
    }
}
