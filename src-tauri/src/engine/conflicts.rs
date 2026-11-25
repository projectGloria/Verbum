use crate::models::{AppProfile, ConflictIssue, ConflictKind, ProfileMode, Snippet, TriggerMode};
use regex::Regex;
use std::collections::{HashMap, HashSet};

fn scopes_overlap(
    a_profile: &Option<String>,
    b_profile: &Option<String>,
    profiles: &HashMap<&str, &AppProfile>,
) -> bool {
    match (a_profile, b_profile) {
        (None, _) | (_, None) => true,
        (Some(pa), Some(pb)) if pa == pb => true,
        (Some(pa), Some(pb)) => {
            let prof_a = profiles.get(pa.as_str());
            let prof_b = profiles.get(pb.as_str());
            match (prof_a, prof_b) {
                (Some(a), Some(b)) if a.mode == ProfileMode::Allow && b.mode == ProfileMode::Allow => {
                    a.exe_patterns
                        .iter()
                        .any(|exe| b.exe_patterns.iter().any(|other| other == exe))
                }
                _ => true,
            }
        }
    }
}

fn extract_nested_triggers(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("{{snippet:") {
        let after = &rest[start + "{{snippet:".len()..];
        if let Some(end) = after.find("}}") {
            let inner = after[..end].trim();
            let trig = inner.split('|').next().unwrap_or("").trim();
            if !trig.is_empty() {
                out.push(trig.to_string());
            }
            rest = &after[end + 2..];
        } else {
            break;
        }
    }
    out
}

pub fn analyze_conflicts(snippets: &[Snippet], profiles: &[AppProfile]) -> Vec<ConflictIssue> {
    let mut issues = Vec::new();
    let active: Vec<&Snippet> = snippets.iter().filter(|s| s.enabled).collect();
    let profile_map: HashMap<&str, &AppProfile> =
        profiles.iter().map(|p| (p.id.as_str(), p)).collect();

    // 1. Validate regex triggers
    for s in &active {
        if s.trigger_mode == TriggerMode::Regex {
            for trig in &s.triggers {
                if let Err(err) = Regex::new(trig) {
                    issues.push(ConflictIssue {
                        kind: ConflictKind::InvalidRegex,
                        snippet_id: s.id.clone(),
                        snippet_label: s.label.clone(),
                        other_snippet_id: None,
                        other_snippet_label: None,
                        trigger: trig.clone(),
                        message: format!("Invalid regex trigger `{trig}`: {err}"),
                    });
                }
            }
        }
    }

    // 2. Duplicate triggers & instant prefix shadowing
    for i in 0..active.len() {
        for j in (i + 1)..active.len() {
            let a = active[i];
            let b = active[j];
            if !scopes_overlap(&a.app_profile_id, &b.app_profile_id, &profile_map) {
                continue;
            }
            for ta in &a.triggers {
                for tb in &b.triggers {
                    if ta == tb && a.trigger_mode == b.trigger_mode {
                        issues.push(ConflictIssue {
                            kind: ConflictKind::DuplicateTrigger,
                            snippet_id: a.id.clone(),
                            snippet_label: a.label.clone(),
                            other_snippet_id: Some(b.id.clone()),
                            other_snippet_label: Some(b.label.clone()),
                            trigger: ta.clone(),
                            message: format!(
                                "Duplicate trigger `{ta}` shared with \"{}\".",
                                b.label
                            ),
                        });
                        continue;
                    }

                    if a.trigger_mode == TriggerMode::Instant
                        && b.trigger_mode != TriggerMode::Regex
                        && tb.starts_with(ta.as_str())
                        && tb.len() > ta.len()
                    {
                        issues.push(ConflictIssue {
                            kind: ConflictKind::PrefixShadow,
                            snippet_id: a.id.clone(),
                            snippet_label: a.label.clone(),
                            other_snippet_id: Some(b.id.clone()),
                            other_snippet_label: Some(b.label.clone()),
                            trigger: ta.clone(),
                            message: format!(
                                "Instant trigger `{ta}` fires before `{tb}` (\"{}\") can complete.",
                                b.label
                            ),
                        });
                    } else if b.trigger_mode == TriggerMode::Instant
                        && a.trigger_mode != TriggerMode::Regex
                        && ta.starts_with(tb.as_str())
                        && ta.len() > tb.len()
                    {
                        issues.push(ConflictIssue {
                            kind: ConflictKind::PrefixShadow,
                            snippet_id: b.id.clone(),
                            snippet_label: b.label.clone(),
                            other_snippet_id: Some(a.id.clone()),
                            other_snippet_label: Some(a.label.clone()),
                            trigger: tb.clone(),
                            message: format!(
                                "Instant trigger `{tb}` fires before `{ta}` (\"{}\") can complete.",
                                a.label
                            ),
                        });
                    }
                }
            }
        }
    }

    // 3. Circular {{snippet:...}} reference detection
    let mut trigger_to_snippet: HashMap<&str, &Snippet> = HashMap::new();
    for s in &active {
        for t in &s.triggers {
            trigger_to_snippet.insert(t.as_str(), s);
        }
    }

    for s in &active {
        let mut visited = HashSet::new();
        let mut stack = Vec::new();
        if has_cycle(s, s, &trigger_to_snippet, &mut visited, &mut stack) {
            issues.push(ConflictIssue {
                kind: ConflictKind::CircularSnippet,
                snippet_id: s.id.clone(),
                snippet_label: s.label.clone(),
                other_snippet_id: None,
                other_snippet_label: None,
                trigger: s.triggers.first().cloned().unwrap_or_default(),
                message: format!(
                    "Circular {{{{snippet:...}}}} reference detected in \"{}\".",
                    s.label
                ),
            });
        }
    }

    issues
}

fn has_cycle<'a>(
    root: &'a Snippet,
    current: &'a Snippet,
    map: &HashMap<&str, &'a Snippet>,
    visited: &mut HashSet<String>,
    stack: &mut Vec<String>,
) -> bool {
    if stack.contains(&current.id) {
        return current.id == root.id || !stack.is_empty();
    }
    if !visited.insert(current.id.clone()) {
        return false;
    }
    stack.push(current.id.clone());
    for target_trig in extract_nested_triggers(&current.body) {
        if let Some(next) = map.get(target_trig.as_str()) {
            if next.id == root.id || has_cycle(root, next, map, visited, stack) {
                return true;
            }
        }
    }
    stack.pop();
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::BodyType;

    fn mk_snippet(id: &str, label: &str, triggers: &[&str], mode: TriggerMode, body: &str) -> Snippet {
        Snippet {
            id: id.into(),
            folder_id: None,
            label: label.into(),
            triggers: triggers.iter().map(|s| (*s).into()).collect(),
            trigger_mode: mode,
            body: body.into(),
            body_type: BodyType::Plain,
            propagate_case: false,
            enabled: true,
            allow_shell: false,
            allow_http: false,
            app_profile_id: None,
            notes: "".into(),
            tags: vec![],
            usage_count: 0,
            created_at: "".into(),
            updated_at: "".into(),
        }
    }

    #[test]
    fn detects_duplicates_prefix_shadow_regex_and_cycles() {
        let snippets = vec![
            mk_snippet("1", "Short", &[";em"], TriggerMode::Instant, "short"),
            mk_snippet("2", "Email", &[";email"], TriggerMode::Instant, "email"),
            mk_snippet("3", "DupA", &[";dup"], TriggerMode::Word, "a"),
            mk_snippet("4", "DupB", &[";dup"], TriggerMode::Word, "b"),
            mk_snippet("5", "BadRx", &["(unclosed"], TriggerMode::Regex, "x"),
            mk_snippet("6", "LoopA", &[";la"], TriggerMode::Instant, "{{snippet:;lb}}"),
            mk_snippet("7", "LoopB", &[";lb"], TriggerMode::Instant, "{{snippet:;la}}"),
        ];
        let issues = analyze_conflicts(&snippets, &[]);
        assert!(issues.iter().any(|i| i.kind == ConflictKind::PrefixShadow));
        assert!(issues.iter().any(|i| i.kind == ConflictKind::DuplicateTrigger));
        assert!(issues.iter().any(|i| i.kind == ConflictKind::InvalidRegex));
        assert!(issues.iter().any(|i| i.kind == ConflictKind::CircularSnippet));
    }
}
