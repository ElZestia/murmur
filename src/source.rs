//! Reads what Apple Music is playing right now. One `now_playing()` per OS.

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64, // seconds
    pub position: f64, // seconds
    pub paused: bool,
}

impl Track {
    /// Identity of a song: the same song reports the same key whatever its position.
    pub fn key(&self) -> String {
        format!("{}\0{}\0{}", self.title, self.artist, self.album)
    }
}

#[cfg(target_os = "macos")]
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

#[cfg(target_os = "macos")]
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
    })
}

#[cfg(windows)]
pub fn now_playing() -> Option<Track> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    let manager = Manager::RequestAsync().ok()?.join().ok()?;
    for s in manager.GetSessions().ok()? {
        // Apple Music for Windows registers as "AppleInc.AppleMusicWin_<hash>!App"
        if !s.SourceAppUserModelId().ok()?.to_string_lossy().contains("AppleMusic") {
            continue;
        }
        let Some(paused) = paused_from_status(s.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?.0) else {
            continue;
        };
        let props = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let tl = s.GetTimelineProperties().ok()?;
        let ticks = 1e7; // WinRT TimeSpan/DateTime unit is 100ns
        // Position is a snapshot taken at LastUpdatedTime; add the time elapsed since then
        let now = windows_now_ticks();
        let since = if paused { 0.0 } else { (now - tl.LastUpdatedTime().ok()?.universal_time).max(0) as f64 / ticks };
        let duration = (tl.EndTime().ok()?.duration - tl.StartTime().ok()?.duration) as f64 / ticks;
        let position = (tl.Position().ok()?.duration as f64 / ticks + since).min(duration);
        let (artist, album) = split_artist(props.Artist().ok()?.to_string_lossy(), props.AlbumTitle().ok()?.to_string_lossy());
        return Some(Track { title: props.Title().ok()?.to_string_lossy(), artist, album, duration, position, paused });
    }
    None
}

// Raw GlobalSystemMediaTransportControlsSessionPlaybackStatus: Stopped = 3, Playing = 4, Paused = 5.
// Some(paused) for a playing or paused session, None for anything else (stopped, closed, changing).
#[cfg_attr(not(windows), allow(dead_code))]
fn paused_from_status(raw: i32) -> Option<bool> {
    match raw {
        4 => Some(false), // Playing
        5 => Some(true),  // Paused
        _ => None,
    }
}

#[cfg(windows)]
fn windows_now_ticks() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    const UNIX_TO_1601: i64 = 116_444_736_000_000_000;
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as i64 / 100).unwrap_or(0) + UNIX_TO_1601
}

// shortcut: iTunes-family players have reported "Artist — Album" in the artist field with an empty
// album; unverified for Apple Music for Windows, drop this if it reports the album properly.
#[cfg_attr(not(windows), allow(dead_code))]
fn split_artist(artist: String, album: String) -> (String, String) {
    match artist.split_once(" — ") {
        Some((a, b)) if album.is_empty() => (a.into(), b.into()),
        _ => (artist, album),
    }
}

// shortcut: Linux has no desktop player source yet (browser extension still feeds presence); add MPRIS when wanted.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn now_playing() -> Option<Track> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn parses_applescript_output() {
        let t = parse("Song\tArtist\tAlbum\t212,5\t10.25\tplaying\n").unwrap();
        assert_eq!((t.duration, t.position), (212.5, 10.25));
        assert!(!t.paused);
        assert!(parse("").is_none());
        assert!(parse("Song\tArtist\tAlbum\tx\t1\tplaying").is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn parses_paused_state() {
        assert!(parse("Song\tArtist\tAlbum\t212,5\t10.25\tpaused\n").unwrap().paused);
        assert!(parse("Song\tArtist\tAlbum\t212,5\t10.25\tstopped\n").is_none());
        assert!(parse("Song\tArtist\tAlbum\t212,5\t10.25\n").is_none()); // old 5-column format
    }

    #[test]
    fn maps_windows_playback_status() {
        assert_eq!(paused_from_status(4), Some(false)); // Playing
        assert_eq!(paused_from_status(5), Some(true)); // Paused
        assert_eq!(paused_from_status(3), None); // Stopped
        assert_eq!(paused_from_status(0), None); // Closed
    }

    #[test]
    fn splits_combined_artist_only_without_album() {
        assert_eq!(split_artist("A — B".into(), "".into()), ("A".into(), "B".into()));
        assert_eq!(split_artist("A — B".into(), "C".into()), ("A — B".into(), "C".into()));
    }
}
