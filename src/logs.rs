//! In-memory app log, shown in the Logs window. Lines are kept until the app quits.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

// shortcut: in memory only, so logs are gone after a restart; write to a file if they must survive, capped at 500 lines
const MAX_LINES: usize = 500;

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Appends a timestamped line (UTC, no timezone library), dropping the oldest when full.
pub fn push(msg: &str) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let line = format!("{:02}:{:02}:{:02}  {msg}", secs / 3600 % 24, secs / 60 % 60, secs % 60);
    let mut lines = LINES.lock().unwrap_or_else(|e| e.into_inner());
    lines.push_back(line);
    while lines.len() > MAX_LINES {
        lines.pop_front();
    }
}

pub fn snapshot() -> Vec<String> {
    LINES.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushed_lines_are_timestamped_and_kept_in_order() {
        push("first thing");
        push("second thing");
        let all = snapshot();
        let (a, b) = (all.iter().position(|l| l.ends_with("first thing")), all.iter().position(|l| l.ends_with("second thing")));
        assert!(a.is_some() && b.is_some() && a < b);
        assert_eq!(all.iter().find(|l| l.ends_with("first thing")).unwrap().len(), "00:00:00  first thing".len());
    }

    #[test]
    fn keeps_only_the_newest_lines() {
        for i in 0..MAX_LINES + 20 {
            push(&format!("line {i}"));
        }
        let all = snapshot();
        assert!(all.len() <= MAX_LINES);
        assert!(all.last().unwrap().ends_with(&format!("line {}", MAX_LINES + 19)));
    }
}
