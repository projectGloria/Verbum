use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct LastExpansion {
    pub hwnd: isize,
    pub trigger_text: String,
    pub expanded_chars: usize,
    pub cursor_rewind: usize,
    pub created_at: Instant,
}

#[derive(Debug, Default)]
pub struct UndoTracker {
    last: Option<LastExpansion>,
}

impl UndoTracker {
    pub fn record(&mut self, hwnd: isize, trigger_text: String, expanded_chars: usize, cursor_rewind: usize) {
        self.last = Some(LastExpansion {
            hwnd,
            trigger_text,
            expanded_chars,
            cursor_rewind,
            created_at: Instant::now(),
        });
    }

    pub fn clear(&mut self) {
        self.last = None;
    }

    pub fn take_if_valid(&mut self, current_hwnd: isize, max_age_secs: u64) -> Option<LastExpansion> {
        let entry = self.last.take()?;
        let fresh = entry.created_at.elapsed() <= Duration::from_secs(max_age_secs.max(1));
        if fresh && entry.hwnd == current_hwnd {
            Some(entry)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_returns_once_for_matching_hwnd_and_clears() {
        let mut tracker = UndoTracker::default();
        tracker.record(42, ";sig".into(), 20, 0);
        assert!(tracker.take_if_valid(99, 5).is_none());

        tracker.record(42, ";sig".into(), 20, 0);
        let u = tracker.take_if_valid(42, 5).expect("valid undo");
        assert_eq!(u.trigger_text, ";sig");
        assert!(tracker.take_if_valid(42, 5).is_none());
    }
}
