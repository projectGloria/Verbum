use crate::models::{AppProfile, PasteChord, ProfileMode, Snippet, TriggerMode};
use crate::platform::ActiveAppContext;
use regex::Regex;
use std::collections::HashMap;

const BUILTIN_SENSITIVE_EXES: &[&str] = &[
    "keepass.exe",
    "keepassxc.exe",
    "1password.exe",
    "bitwarden.exe",
    "dashlane.exe",
    "lastpass.exe",
    "credentialuibroker.exe",
    "consent.exe",
];

#[derive(Debug, Clone)]
pub struct CompiledProfile {
    pub id: String,
    pub mode: ProfileMode,
    pub exe_patterns: Vec<String>,
    pub title_regex: Option<Regex>,
    pub paste_chord: PasteChord,
    pub enabled: bool,
}

impl CompiledProfile {
    pub fn from_model(p: &AppProfile) -> Self {
        let title_regex = p
            .title_regex
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .and_then(|pat| Regex::new(pat).ok());
        Self {
            id: p.id.clone(),
            mode: p.mode,
            exe_patterns: p.exe_patterns.iter().map(|s| s.to_lowercase()).collect(),
            title_regex,
            paste_chord: p.paste_chord,
            enabled: p.enabled,
        }
    }

    pub fn matches_app(&self, app: &ActiveAppContext) -> bool {
        if !self.enabled {
            return false;
        }
        let exe = app.exe_name.to_lowercase();
        let exe_match = if self.exe_patterns.is_empty() {
            true
        } else {
            self.exe_patterns.iter().any(|pat| {
                if pat.contains('*') {
                    let clean = pat.trim_matches('*');
                    exe.contains(clean)
                } else {
                    exe == *pat
                }
            })
        };
        if !exe_match {
            return false;
        }
        if let Some(rx) = &self.title_regex {
            rx.is_match(&app.window_title)
        } else {
            true
        }
    }
}

#[derive(Debug, Clone)]
pub struct InstantEntry {
    pub trigger: String,
    pub snippet: Snippet,
}

#[derive(Debug, Clone)]
pub struct WordEntry {
    pub trigger: String,
    pub snippet: Snippet,
}

#[derive(Debug, Clone)]
pub struct RegexEntry {
    pub pattern: String,
    pub regex: Regex,
    pub snippet: Snippet,
}

#[derive(Debug, Clone)]
pub struct MatchHit {
    pub snippet: Snippet,
    pub trigger_typed: String,
    pub delete_chars: usize,
    pub trailing_delimiter: Option<String>,
    pub regex_captures: HashMap<String, String>,
    pub paste_chord: PasteChord,
}

#[derive(Debug, Clone)]
pub struct SnippetIndex {
    pub instant: Vec<InstantEntry>,
    pub word: Vec<WordEntry>,
    pub regex: Vec<RegexEntry>,
    pub profiles: HashMap<String, CompiledProfile>,
    pub all_profiles: Vec<CompiledProfile>,
    pub trigger_lookup: HashMap<String, Snippet>,
}

impl SnippetIndex {
    pub fn compile(snippets: &[Snippet], profiles: &[AppProfile]) -> Self {
        let mut compiled_profiles = Vec::new();
        let mut profile_map = HashMap::new();
        for p in profiles {
            let cp = CompiledProfile::from_model(p);
            profile_map.insert(cp.id.clone(), cp.clone());
            compiled_profiles.push(cp);
        }

        let mut instant = Vec::new();
        let mut word = Vec::new();
        let mut regex = Vec::new();
        let mut trigger_lookup = HashMap::new();

        for s in snippets.iter().filter(|s| s.enabled) {
            for trig in &s.triggers {
                if trig.is_empty() {
                    continue;
                }
                trigger_lookup
                    .entry(trig.clone())
                    .or_insert_with(|| s.clone());

                match s.trigger_mode {
                    TriggerMode::Instant => instant.push(InstantEntry {
                        trigger: trig.clone(),
                        snippet: s.clone(),
                    }),
                    TriggerMode::Word => word.push(WordEntry {
                        trigger: trig.clone(),
                        snippet: s.clone(),
                    }),
                    TriggerMode::Regex => {
                        let anchored = if trig.ends_with('$') {
                            trig.clone()
                        } else {
                            format!("{trig}$")
                        };
                        if let Ok(rx) = Regex::new(&anchored) {
                            regex.push(RegexEntry {
                                pattern: trig.clone(),
                                regex: rx,
                                snippet: s.clone(),
                            });
                        }
                    }
                }
            }
        }

        // Longest trigger first for deterministic matching
        instant.sort_by(|a, b| b.trigger.len().cmp(&a.trigger.len()));
        word.sort_by(|a, b| b.trigger.len().cmp(&a.trigger.len()));

        Self {
            instant,
            word,
            regex,
            profiles: profile_map,
            all_profiles: compiled_profiles,
            trigger_lookup,
        }
    }

    pub fn active_trigger_count(&self) -> usize {
        self.instant.len() + self.word.len() + self.regex.len()
    }

    pub fn is_sensitive_app(app: &ActiveAppContext) -> bool {
        let exe = app.exe_name.to_lowercase();
        if BUILTIN_SENSITIVE_EXES.iter().any(|&s| exe == s) {
            return true;
        }
        let title_lower = app.window_title.to_lowercase();
        title_lower.contains("windows security") && exe == "explorer.exe"
    }

    pub fn resolve_paste_chord(&self, snippet: &Snippet, app: &ActiveAppContext) -> PasteChord {
        if let Some(pid) = &snippet.app_profile_id {
            if let Some(prof) = self.profiles.get(pid) {
                if prof.matches_app(app) && prof.paste_chord != PasteChord::Auto {
                    return prof.paste_chord;
                }
            }
        }
        for prof in &self.all_profiles {
            if prof.mode == ProfileMode::Allow
                && prof.paste_chord != PasteChord::Auto
                && prof.matches_app(app)
            {
                return prof.paste_chord;
            }
        }
        PasteChord::Auto
    }

    fn snippet_allowed_in_app(&self, snippet: &Snippet, app: &ActiveAppContext) -> bool {
        if Self::is_sensitive_app(app) {
            return false;
        }
        // Any enabled global Deny profile matching this app blocks expansion
        for prof in &self.all_profiles {
            if prof.mode == ProfileMode::Deny && prof.matches_app(app) {
                return false;
            }
        }
        // If snippet specifies an explicit AppProfile, enforce it
        if let Some(pid) = &snippet.app_profile_id {
            if let Some(prof) = self.profiles.get(pid) {
                let matched = prof.matches_app(app);
                return match prof.mode {
                    ProfileMode::Allow => matched,
                    ProfileMode::Deny => !matched,
                };
            }
        }
        true
    }

    pub fn match_instant(&self, buffer: &str, app: &ActiveAppContext) -> Option<MatchHit> {
        for entry in &self.instant {
            if buffer.ends_with(&entry.trigger)
                && self.snippet_allowed_in_app(&entry.snippet, app)
            {
                return Some(MatchHit {
                    paste_chord: self.resolve_paste_chord(&entry.snippet, app),
                    snippet: entry.snippet.clone(),
                    trigger_typed: entry.trigger.clone(),
                    delete_chars: entry.trigger.chars().count(),
                    trailing_delimiter: None,
                    regex_captures: HashMap::new(),
                });
            }
        }

        for entry in &self.regex {
            if !self.snippet_allowed_in_app(&entry.snippet, app) {
                continue;
            }
            if let Some(caps) = entry.regex.captures(buffer) {
                let Some(full) = caps.get(0) else {
                    continue;
                };
                let matched_str = full.as_str().to_string();
                let mut map = HashMap::new();
                for (idx, m) in caps.iter().enumerate() {
                    if let Some(val) = m {
                        map.insert(idx.to_string(), val.as_str().to_string());
                    }
                }
                for name in entry.regex.capture_names().flatten() {
                    if let Some(val) = caps.name(name) {
                        map.insert(name.to_string(), val.as_str().to_string());
                    }
                }
                return Some(MatchHit {
                    paste_chord: self.resolve_paste_chord(&entry.snippet, app),
                    snippet: entry.snippet.clone(),
                    delete_chars: matched_str.chars().count(),
                    trigger_typed: matched_str,
                    trailing_delimiter: None,
                    regex_captures: map,
                });
            }
        }

        None
    }

    pub fn match_word(
        &self,
        buffer_before_delim: &str,
        delimiter: &str,
        app: &ActiveAppContext,
    ) -> Option<MatchHit> {
        for entry in &self.word {
            if !self.snippet_allowed_in_app(&entry.snippet, app) {
                continue;
            }
            let trig_len = entry.trigger.len();
            if buffer_before_delim.len() < trig_len {
                continue;
            }
            let split_idx = buffer_before_delim.len() - trig_len;
            if !buffer_before_delim.is_char_boundary(split_idx) {
                continue;
            }
            let tail = &buffer_before_delim[split_idx..];
            let case_match = if entry.snippet.propagate_case {
                tail.eq_ignore_ascii_case(&entry.trigger)
            } else {
                tail == entry.trigger
            };
            if !case_match {
                continue;
            }
            let prev_char = buffer_before_delim[..split_idx].chars().next_back();
            let boundary_ok = match prev_char {
                None => true,
                Some(ch) => is_word_delimiter(ch),
            };
            if boundary_ok {
                return Some(MatchHit {
                    paste_chord: self.resolve_paste_chord(&entry.snippet, app),
                    snippet: entry.snippet.clone(),
                    trigger_typed: tail.to_string(),
                    delete_chars: tail.chars().count() + delimiter.chars().count(),
                    trailing_delimiter: Some(delimiter.to_string()),
                    regex_captures: HashMap::new(),
                });
            }
        }
        None
    }
}

pub fn is_word_delimiter(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '.' | ',' | '!' | '?' | ';' | ':' | ')' | ']' | '}' | '"' | '\'' | '/' | '-' | '(' | '[' | '{'
        )
}

pub fn apply_case_propagation(trigger_typed: &str, replacement: &str) -> String {
    let letters: Vec<char> = trigger_typed.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.is_empty() {
        return replacement.to_string();
    }
    if letters.iter().all(|c| c.is_uppercase()) {
        return replacement.to_uppercase();
    }
    if letters[0].is_uppercase() && letters.iter().skip(1).all(|c| c.is_lowercase()) {
        let mut chars = replacement.chars();
        return match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        };
    }
    replacement.to_string()
}

#[derive(Debug, Default)]
pub struct RollingBuffer {
    buf: String,
    max_chars: usize,
}

impl RollingBuffer {
    pub fn new(max_chars: usize) -> Self {
        Self {
            buf: String::with_capacity(max_chars),
            max_chars,
        }
    }

    pub fn push_str(&mut self, s: &str) {
        self.buf.push_str(s);
        let count = self.buf.chars().count();
        if count > self.max_chars {
            let drop_n = count - self.max_chars;
            if let Some((idx, _)) = self.buf.char_indices().nth(drop_n) {
                self.buf.drain(..idx);
            }
        }
    }

    pub fn pop_char(&mut self) {
        self.buf.pop();
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    pub fn as_str(&self) -> &str {
        &self.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::BodyType;

    fn mk(id: &str, trig: &str, mode: TriggerMode, prop_case: bool, profile_id: Option<&str>) -> Snippet {
        Snippet {
            id: id.into(),
            folder_id: None,
            label: id.into(),
            triggers: vec![trig.into()],
            trigger_mode: mode,
            body: "by the way".into(),
            body_type: BodyType::Plain,
            propagate_case: prop_case,
            enabled: true,
            allow_shell: false,
            allow_http: false,
            app_profile_id: profile_id.map(|s| s.into()),
            notes: "".into(),
            tags: vec![],
            usage_count: 0,
            created_at: "".into(),
            updated_at: "".into(),
        }
    }

    #[test]
    fn matches_instant_word_regex_and_case_propagation() {
        let snippets = vec![
            mk("1", ";em", TriggerMode::Instant, false, None),
            mk("2", ";email", TriggerMode::Instant, false, None),
            mk("3", "btw", TriggerMode::Word, true, None),
            mk("4", r"::sum\((?<a>\d+),(?<b>\d+)\)", TriggerMode::Regex, false, None),
        ];
        let profiles = vec![AppProfile {
            id: "pw".into(),
            name: "PW".into(),
            mode: ProfileMode::Deny,
            exe_patterns: vec!["keepass.exe".into()],
            title_regex: None,
            paste_chord: PasteChord::Auto,
            enabled: true,
        }];
        let index = SnippetIndex::compile(&snippets, &profiles);
        let notepad = ActiveAppContext {
            hwnd: 1,
            exe_name: "notepad.exe".into(),
            window_title: "Untitled - Notepad".into(),
            class_name: "Notepad".into(),
        };

        // Longest trigger wins on instant match
        let hit = index.match_instant("hello ;email", &notepad).expect("instant");
        assert_eq!(hit.snippet.id, "2");
        assert_eq!(hit.delete_chars, 6);

        // Word match requires word boundary
        assert!(index.match_word("abtw", " ", &notepad).is_none());
        let word_hit = index.match_word("hey Btw", " ", &notepad).expect("word");
        assert_eq!(word_hit.trigger_typed, "Btw");
        assert_eq!(
            apply_case_propagation(&word_hit.trigger_typed, "by the way"),
            "By the way"
        );
        assert_eq!(apply_case_propagation("BTW", "by the way"), "BY THE WAY");

        // Regex captures
        let rx_hit = index
            .match_instant("result ::sum(12,30)", &notepad)
            .expect("regex");
        assert_eq!(rx_hit.regex_captures.get("a").unwrap(), "12");
        assert_eq!(rx_hit.regex_captures.get("b").unwrap(), "30");

        // Password manager blocked
        let keepass = ActiveAppContext {
            hwnd: 2,
            exe_name: "keepass.exe".into(),
            window_title: "KeePass".into(),
            class_name: "".into(),
        };
        assert!(index.match_instant(";email", &keepass).is_none());
    }
}
