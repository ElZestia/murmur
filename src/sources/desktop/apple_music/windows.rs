//! Reads the app's Windows media session.

use super::KEY;
use crate::sources::Track;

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
        return Some(Track { title: props.Title().ok()?.to_string_lossy(), artist, album, duration, position, paused, source: KEY });
    }
    None
}

// Raw GlobalSystemMediaTransportControlsSessionPlaybackStatus: Stopped = 3, Playing = 4, Paused = 5.
// Some(paused) for a playing or paused session, None for anything else (stopped, closed, changing).
fn paused_from_status(raw: i32) -> Option<bool> {
    match raw {
        4 => Some(false), // Playing
        5 => Some(true),  // Paused
        _ => None,
    }
}

fn windows_now_ticks() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    const UNIX_TO_1601: i64 = 116_444_736_000_000_000;
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as i64 / 100).unwrap_or(0) + UNIX_TO_1601
}

// shortcut: iTunes-family players have reported "Artist — Album" in the artist field with an empty
// album; unverified for Apple Music for Windows, drop this if it reports the album properly.
fn split_artist(artist: String, album: String) -> (String, String) {
    match artist.split_once(" — ") {
        Some((a, b)) if album.is_empty() => (a.into(), b.into()),
        _ => (artist, album),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
