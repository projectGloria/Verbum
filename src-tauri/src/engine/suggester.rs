use crate::engine::matcher::SnippetIndex;
use crate::platform::ActiveAppContext;
use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct SmartSuggester {
    current_phrase: String,
    counts: HashMap<String, i64>,
    promoted: HashMap<String, i64>,
}

impl SmartSuggester {
    pub fn push_text(
        &mut self,
        text: &str,
        app: &ActiveAppContext,
        enabled: bool,
        threshold: i64,
    ) -> Option<(String, i64)> {
        if !enabled || SnippetIndex::is_sensitive_app(app) {
            self.current_phrase.clear();
            return None;
        }

        let mut promoted_hit = None;
        for ch in text.chars() {
            if matches!(ch, '\n' | '\r' | '.' | '!' | '?') {
                if let Some(hit) = self.finalize_phrase(threshold) {
                    promoted_hit = Some(hit);
                }
            } else if !ch.is_control() {
                if self.current_phrase.chars().count() < 160 {
                    self.current_phrase.push(ch);
                } else {
                    self.current_phrase.clear();
                }
            }
        }
        promoted_hit
    }

    pub fn pop_char(&mut self) {
        self.current_phrase.pop();
    }

    pub fn reset_buffer(&mut self) {
        self.current_phrase.clear();
    }

    fn finalize_phrase(&mut self, threshold: i64) -> Option<(String, i64)> {
        let candidate = self.current_phrase.trim().to_string();
        self.current_phrase.clear();

        if !is_meaningful_phrase(&candidate) {
            return None;
        }

        let count = self.counts.entry(candidate.clone()).or_insert(0);
        *count += 1;
        let current = *count;

        if current >= threshold.max(2) {
            let last_promoted = self.promoted.get(&candidate).copied().unwrap_or(0);
            if current > last_promoted {
                self.promoted.insert(candidate.clone(), current);
                return Some((candidate, current));
            }
        }
        None
    }
}

fn is_meaningful_phrase(s: &str) -> bool {
    let char_count = s.chars().count();
    if !(15..=140).contains(&char_count) {
        return false;
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    if words.len() < 2 || words.len() > 14 {
        return false;
    }
    let lower = s.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return false;
    }
    if s.chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || c == '-' || c == '/') {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promotes_repeated_phrase_and_ignores_sensitive_apps() {
        let mut sug = SmartSuggester::default();
        let app = ActiveAppContext {
            hwnd: 1,
            exe_name: "outlook.exe".into(),
            window_title: "Inbox".into(),
            class_name: "".into(),
        };
        let keepass = ActiveAppContext {
            hwnd: 2,
            exe_name: "keepass.exe".into(),
            window_title: "KeePass".into(),
            class_name: "".into(),
        };

        for _ in 0..3 {
            assert!(sug
                .push_text("Please let me know when you are free\n", &app, true, 4)
                .is_none());
        }
        let hit = sug
            .push_text("Please let me know when you are free\n", &app, true, 4)
            .expect("4th repetition promotes");
        assert_eq!(hit.0, "Please let me know when you are free");
        assert_eq!(hit.1, 4);

        // Sensitive app suppressed
        for _ in 0..5 {
            assert!(sug
                .push_text("super secret passphrase words\n", &keepass, true, 2)
                .is_none());
        }
    }
}
