use crate::models::{
    AppProfile, AppProfileInput, BodyType, Folder, FolderInput, ImportReport, Snippet,
    SnippetInput, TriggerMode,
};
use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerbumPack {
    pub version: u32,
    pub folders: Vec<Folder>,
    pub profiles: Vec<AppProfile>,
    pub snippets: Vec<Snippet>,
}

pub fn export_verbum_pack(
    folders: &[Folder],
    profiles: &[AppProfile],
    snippets: &[Snippet],
) -> Result<String, String> {
    let pack = VerbumPack {
        version: 1,
        folders: folders.to_vec(),
        profiles: profiles.to_vec(),
        snippets: snippets.to_vec(),
    };
    serde_yaml::to_string(&pack).map_err(|e| format!("Failed to serialize Verbum pack: {e}"))
}

pub fn parse_verbum_pack(yaml_str: &str) -> Result<VerbumPack, String> {
    serde_yaml::from_str::<VerbumPack>(yaml_str)
        .map_err(|e| format!("Failed to parse Verbum YAML pack: {e}"))
}

pub fn folder_to_input(f: Folder) -> FolderInput {
    FolderInput {
        id: Some(f.id),
        name: f.name,
        icon: f.icon,
        color: f.color,
        parent_id: f.parent_id,
        sort_order: f.sort_order,
        app_profile_id: f.app_profile_id,
    }
}

pub fn profile_to_input(p: AppProfile) -> AppProfileInput {
    AppProfileInput {
        id: Some(p.id),
        name: p.name,
        mode: p.mode,
        exe_patterns: p.exe_patterns,
        title_regex: p.title_regex,
        paste_chord: p.paste_chord,
        enabled: p.enabled,
    }
}

pub fn snippet_to_input(s: Snippet) -> SnippetInput {
    SnippetInput {
        id: None,
        folder_id: s.folder_id,
        label: s.label,
        triggers: s.triggers,
        trigger_mode: s.trigger_mode,
        body: s.body,
        body_type: s.body_type,
        propagate_case: s.propagate_case,
        enabled: s.enabled,
        allow_shell: s.allow_shell,
        allow_http: s.allow_http,
        app_profile_id: s.app_profile_id,
        notes: s.notes,
        tags: s.tags,
    }
}

#[derive(Debug, Deserialize)]
struct EspansoFile {
    #[serde(default)]
    matches: Vec<EspansoMatch>,
}

#[derive(Debug, Deserialize)]
struct EspansoMatch {
    trigger: Option<String>,
    triggers: Option<Vec<String>>,
    regex: Option<String>,
    replace: Option<String>,
    markdown: Option<String>,
    html: Option<String>,
    image_path: Option<String>,
    label: Option<String>,
    #[serde(default)]
    word: bool,
    #[serde(default)]
    propagate_case: bool,
    #[serde(default)]
    vars: Vec<EspansoVar>,
}

#[derive(Debug, Deserialize)]
struct EspansoVar {
    name: String,
    #[serde(rename = "type")]
    var_type: String,
    #[serde(default)]
    params: HashMap<String, Value>,
}

fn value_as_str(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

fn translate_espanso_var(var: &EspansoVar, warnings: &mut Vec<String>) -> Option<String> {
    match var.var_type.as_str() {
        "date" => {
            let fmt = value_as_str(var.params.get("format")).unwrap_or_else(|| "%Y-%m-%d".into());
            if let Some(offset) = var.params.get("offset").and_then(|v| v.as_i64()) {
                Some(format!("{{{{date:+{offset}s:{fmt}}}}}"))
            } else {
                Some(format!("{{{{date:{fmt}}}}}"))
            }
        }
        "clipboard" => Some("{{clipboard}}".into()),
        "random" => {
            if let Some(Value::Sequence(choices)) = var.params.get("choices") {
                let items: Vec<String> = choices
                    .iter()
                    .filter_map(|c| value_as_str(Some(c)))
                    .collect();
                Some(format!("{{{{random:{}}}}}", items.join("|")))
            } else {
                None
            }
        }
        "echo" => value_as_str(var.params.get("echo")),
        "shell" => {
            let cmd = value_as_str(var.params.get("cmd")).unwrap_or_default();
            warnings.push(format!(
                "Shell variable `{}` imported with allow_shell disabled by default for safety.",
                var.name
            ));
            Some(format!("{{{{shell:{cmd}}}}}"))
        }
        "form" => {
            let layout = value_as_str(var.params.get("layout")).unwrap_or_default();
            let mut converted = layout;
            if let Some(Value::Mapping(fields)) = var.params.get("fields") {
                for (k, v) in fields {
                    let Some(fname) = k.as_str() else { continue };
                    let ftype = v
                        .get("type")
                        .and_then(|x| x.as_str())
                        .unwrap_or("text");
                    let mapped_type = match ftype {
                        "choice" | "list" => "select",
                        "multiline" => "multiline",
                        _ => "text",
                    };
                    let token = if let Some(Value::Sequence(vals)) = v.get("values") {
                        let opts: Vec<String> =
                            vals.iter().filter_map(|x| value_as_str(Some(x))).collect();
                        format!("{{{{form:{fname}|type={mapped_type}|options={}}}}}", opts.join(","))
                    } else {
                        format!("{{{{form:{fname}|type={mapped_type}}}}}")
                    };
                    converted = converted.replace(&format!("[[{fname}]]"), &token);
                }
            }
            Some(converted)
        }
        other => {
            warnings.push(format!(
                "Unsupported Espanso variable type `{other}` for `{}`.",
                var.name
            ));
            None
        }
    }
}

pub fn import_espanso_yaml(
    yaml_str: &str,
    target_folder_id: Option<String>,
) -> Result<(Vec<SnippetInput>, ImportReport), String> {
    let parsed: EspansoFile =
        serde_yaml::from_str(yaml_str).map_err(|e| format!("Invalid Espanso YAML: {e}"))?;

    let mut snippets = Vec::new();
    let mut warnings = Vec::new();
    let mut skipped = 0usize;

    for m in parsed.matches {
        let mut triggers = Vec::new();
        let mut mode = if m.word {
            TriggerMode::Word
        } else {
            TriggerMode::Instant
        };

        if let Some(rx) = m.regex {
            triggers.push(rx);
            mode = TriggerMode::Regex;
        } else {
            if let Some(t) = m.trigger {
                triggers.push(t);
            }
            if let Some(ts) = m.triggers {
                triggers.extend(ts);
            }
        }

        if triggers.is_empty() {
            skipped += 1;
            warnings.push("Skipped match entry with no trigger or regex.".into());
            continue;
        }

        let (mut body, body_type) = if let Some(r) = m.replace {
            (r, BodyType::Plain)
        } else if let Some(md) = m.markdown {
            (md, BodyType::Markdown)
        } else if let Some(html) = m.html {
            (html, BodyType::Html)
        } else if let Some(img) = m.image_path {
            (img, BodyType::Image)
        } else {
            skipped += 1;
            warnings.push(format!(
                "Skipped trigger `{}` because it has no replace/markdown/html/image_path.",
                triggers[0]
            ));
            continue;
        };

        let mut uses_shell = false;
        for var in &m.vars {
            if var.var_type == "shell" {
                uses_shell = true;
            }
            if let Some(replacement) = translate_espanso_var(var, &mut warnings) {
                body = body.replace(&format!("{{{{{}}}}}", var.name), &replacement);
            }
        }

        if uses_shell {
            warnings.push(format!(
                "Trigger `{}` uses {{{{shell:...}}}} — enable 'Allow Shell' on the snippet if trusted.",
                triggers[0]
            ));
        }

        let label = m
            .label
            .filter(|l| !l.trim().is_empty())
            .unwrap_or_else(|| triggers[0].clone());

        snippets.push(SnippetInput {
            id: None,
            folder_id: target_folder_id.clone(),
            label,
            triggers,
            trigger_mode: mode,
            body,
            body_type,
            propagate_case: m.propagate_case,
            enabled: true,
            allow_shell: false,
            allow_http: false,
            app_profile_id: None,
            notes: "Imported from Espanso YAML.".into(),
            tags: vec!["espanso-import".into()],
        });
    }

    let report = ImportReport {
        imported: snippets.len(),
        skipped,
        warnings,
    };
    Ok((snippets, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_espanso_v2_matches() {
        let yaml = r#"
matches:
  - trigger: ":hi"
    replace: "Hello {{clipboard}} on {{mydate}}"
    word: true
    propagate_case: true
    vars:
      - name: mydate
        type: date
        params:
          format: "%Y-%m-%d"
      - name: clipboard
        type: clipboard
  - triggers: [":md", ":markdown"]
    markdown: "**Bold** text"
  - regex: ":greet (?P<name>\\w+)"
    replace: "Hi {{name}}"
"#;
        let (items, report) = import_espanso_yaml(yaml, None).expect("import");
        assert_eq!(report.imported, 3);
        assert_eq!(report.skipped, 0);
        assert_eq!(items[0].trigger_mode, TriggerMode::Word);
        assert!(items[0].propagate_case);
        assert_eq!(items[0].body, "Hello {{clipboard}} on {{date:%Y-%m-%d}}");
        assert_eq!(items[1].body_type, BodyType::Markdown);
        assert_eq!(items[1].triggers, vec![":md", ":markdown"]);
        assert_eq!(items[2].trigger_mode, TriggerMode::Regex);
    }

    #[test]
    fn roundtrips_verbum_pack() {
        let pack_yaml = export_verbum_pack(&[], &[], &[]).expect("export");
        let parsed = parse_verbum_pack(&pack_yaml).expect("parse");
        assert_eq!(parsed.version, 1);
    }
}
