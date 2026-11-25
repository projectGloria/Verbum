use crate::models::{
    AnalyticsSummary, AppProfile, AppProfileInput, AppSettings, BodyType, DailyPoint, Folder,
    FolderInput, PasteChord, PhraseSuggestion, ProfileMode, Snippet, SnippetInput, SnippetVersion,
    SuggestionStatus, TopAppStat, TopSnippetStat, TriggerMode,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("record not found: {0}")]
    NotFound(String),
}

pub type DbResult<T> = Result<T, DbError>;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> DbResult<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init()?;
        Ok(db)
    }

    pub fn open_in_memory() -> DbResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init()?;
        Ok(db)
    }

    fn init(&self) -> DbResult<()> {
        {
            let conn = self.conn.lock().expect("db lock poisoned");
            conn.execute_batch(include_str!("schema.sql"))?;
        }
        self.seed_if_empty()?;
        Ok(())
    }

    fn seed_if_empty(&self) -> DbResult<()> {
        let count: i64 = {
            let conn = self.conn.lock().expect("db lock poisoned");
            let s_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM snippets", [], |r| r.get(0))?;
            let f_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM folders", [], |r| r.get(0))?;
            s_count + f_count
        };
        if count > 0 {
            return Ok(());
        }

        let pw_profile = self.save_app_profile(AppProfileInput {
            id: Some("profile-password-managers".to_string()),
            name: "Password Managers (Protected)".to_string(),
            mode: ProfileMode::Deny,
            exe_patterns: vec![
                "keepass.exe".into(),
                "keepassxc.exe".into(),
                "1password.exe".into(),
                "bitwarden.exe".into(),
                "dashlane.exe".into(),
                "lastpass.exe".into(),
            ],
            title_regex: None,
            paste_chord: PasteChord::Auto,
            enabled: true,
        })?;

        let term_profile = self.save_app_profile(AppProfileInput {
            id: Some("profile-terminals".to_string()),
            name: "Terminals (Shift+Insert)".to_string(),
            mode: ProfileMode::Allow,
            exe_patterns: vec![
                "windowsterminal.exe".into(),
                "mintty.exe".into(),
                "alacritty.exe".into(),
                "wezterm-gui.exe".into(),
                "conhost.exe".into(),
            ],
            title_regex: None,
            paste_chord: PasteChord::ShiftInsert,
            enabled: true,
        })?;
        let _ = (&pw_profile, &term_profile);

        let f_general = self.save_folder(FolderInput {
            id: Some("folder-general".to_string()),
            name: "General".to_string(),
            icon: "sparkles".to_string(),
            color: "#6366f1".to_string(),
            parent_id: None,
            sort_order: 1,
            app_profile_id: None,
        })?;
        let f_email = self.save_folder(FolderInput {
            id: Some("folder-email".to_string()),
            name: "Email & Forms".to_string(),
            icon: "mail".to_string(),
            color: "#10b981".to_string(),
            parent_id: None,
            sort_order: 2,
            app_profile_id: None,
        })?;
        let f_eng = self.save_folder(FolderInput {
            id: Some("folder-eng".to_string()),
            name: "Engineering".to_string(),
            icon: "code".to_string(),
            color: "#f59e0b".to_string(),
            parent_id: None,
            sort_order: 3,
            app_profile_id: None,
        })?;

        let starter_snippets = vec![
            SnippetInput {
                id: None,
                folder_id: Some(f_general.id.clone()),
                label: "ISO Date".into(),
                triggers: vec![";date".into()],
                trigger_mode: TriggerMode::Instant,
                body: "{{date:%Y-%m-%d}}".into(),
                body_type: BodyType::Plain,
                propagate_case: false,
                enabled: true,
                allow_shell: false,
                allow_http: false,
                app_profile_id: None,
                notes: "Inserts today's date in ISO-8601 format.".into(),
                tags: vec!["dates".into(), "utility".into()],
            },
            SnippetInput {
                id: None,
                folder_id: Some(f_general.id.clone()),
                label: "By The Way (Smart Case)".into(),
                triggers: vec!["btw".into()],
                trigger_mode: TriggerMode::Word,
                body: "by the way".into(),
                body_type: BodyType::Plain,
                propagate_case: true,
                enabled: true,
                allow_shell: false,
                allow_http: false,
                app_profile_id: None,
                notes: "Word-boundary expansion with smart case propagation (btw / Btw / BTW).".into(),
                tags: vec!["writing".into()],
            },
            SnippetInput {
                id: None,
                folder_id: Some(f_general.id),
                label: "Shrug Kaomoji".into(),
                triggers: vec![";shrug".into()],
                trigger_mode: TriggerMode::Instant,
                body: r"¯\_(ツ)_/¯".into(),
                body_type: BodyType::Plain,
                propagate_case: false,
                enabled: true,
                allow_shell: false,
                allow_http: false,
                app_profile_id: None,
                notes: "Unicode kaomoji test.".into(),
                tags: vec!["fun".into()],
            },
            SnippetInput {
                id: None,
                folder_id: Some(f_email.id),
                label: "Quick Follow-Up Email (Form)".into(),
                triggers: vec![";email".into()],
                trigger_mode: TriggerMode::Instant,
                body: "Hi {{form:name|type=text|label=Recipient Name|required=true}},\n\nFollowing up on {{form:topic|type=text|label=Topic|default=our project update}}.\nTone: {{form:tone|type=select|label=Tone|options=Warm,Concise,Direct|default=Warm}}\nUrgent: {{form:urgent|type=checkbox|label=Flag Urgent|default=false}}\n\nBest,\n$|$".into(),
                body_type: BodyType::Plain,
                propagate_case: false,
                enabled: true,
                allow_shell: false,
                allow_http: false,
                app_profile_id: None,
                notes: "Interactive form popup with cursor placement at signature.".into(),
                tags: vec!["forms".into(), "email".into()],
            },
            SnippetInput {
                id: None,
                folder_id: Some(f_eng.id.clone()),
                label: "Code Fence + Cursor".into(),
                triggers: vec![";code".into()],
                trigger_mode: TriggerMode::Instant,
                body: "```$|$```".into(),
                body_type: BodyType::Plain,
                propagate_case: false,
                enabled: true,
                allow_shell: false,
                allow_http: false,
                app_profile_id: None,
                notes: "Places the caret inside fenced backticks.".into(),
                tags: vec!["markdown".into()],
            },
            SnippetInput {
                id: None,
                folder_id: Some(f_eng.id.clone()),
                label: "Markdown Status Table".into(),
                triggers: vec![";mdtable".into()],
                trigger_mode: TriggerMode::Instant,
                body: "| Item | Owner | Status |\n| --- | --- | --- |\n| $|$ | | Ready |".into(),
                body_type: BodyType::Markdown,
                propagate_case: false,
                enabled: true,
                allow_shell: false,
                allow_http: false,
                app_profile_id: None,
                notes: "Pastes as rich HTML + plain Markdown fallback.".into(),
                tags: vec!["markdown".into(), "rich".into()],
            },
            SnippetInput {
                id: None,
                folder_id: Some(f_eng.id),
                label: "Inline Sum Calculator (Regex + JS)".into(),
                triggers: vec![r"::sum\((?<a>\d+),(?<b>\d+)\)".into()],
                trigger_mode: TriggerMode::Regex,
                body: "{{js:Number(regex.a) + Number(regex.b)}}".into(),
                body_type: BodyType::Plain,
                propagate_case: false,
                enabled: true,
                allow_shell: false,
                allow_http: false,
                app_profile_id: None,
                notes: "Type ::sum(14,28) to expand directly to 42.".into(),
                tags: vec!["regex".into(), "js".into()],
            },
        ];

        for input in starter_snippets {
            self.save_snippet(input)?;
        }

        Ok(())
    }

    pub fn list_folders(&self) -> DbResult<Vec<Folder>> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, icon, color, parent_id, sort_order, app_profile_id
             FROM folders ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Folder {
                id: row.get(0)?,
                name: row.get(1)?,
                icon: row.get(2)?,
                color: row.get(3)?,
                parent_id: row.get(4)?,
                sort_order: row.get(5)?,
                app_profile_id: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn save_folder(&self, input: FolderInput) -> DbResult<Folder> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let id = input.id.unwrap_or_else(|| Uuid::new_v4().to_string());
        conn.execute(
            "INSERT INTO folders (id, name, icon, color, parent_id, sort_order, app_profile_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               icon = excluded.icon,
               color = excluded.color,
               parent_id = excluded.parent_id,
               sort_order = excluded.sort_order,
               app_profile_id = excluded.app_profile_id",
            params![
                id,
                input.name,
                input.icon,
                input.color,
                input.parent_id,
                input.sort_order,
                input.app_profile_id
            ],
        )?;
        Ok(Folder {
            id,
            name: input.name,
            icon: input.icon,
            color: input.color,
            parent_id: input.parent_id,
            sort_order: input.sort_order,
            app_profile_id: input.app_profile_id,
        })
    }

    pub fn delete_folder(&self, id: &str) -> DbResult<()> {
        let conn = self.conn.lock().expect("db lock poisoned");
        conn.execute("DELETE FROM folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    fn fetch_tags_map(conn: &Connection) -> DbResult<HashMap<String, Vec<String>>> {
        let mut stmt = conn.prepare(
            "SELECT st.snippet_id, t.name
             FROM snippet_tags st
             JOIN tags t ON t.id = st.tag_id
             ORDER BY t.name ASC",
        )?;
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (sid, tag) = row?;
            map.entry(sid).or_default().push(tag);
        }
        Ok(map)
    }

    fn sync_snippet_tags(conn: &Connection, snippet_id: &str, tags: &[String]) -> DbResult<()> {
        conn.execute(
            "DELETE FROM snippet_tags WHERE snippet_id = ?1",
            params![snippet_id],
        )?;
        for raw in tags {
            let clean = raw.trim().to_lowercase();
            if clean.is_empty() {
                continue;
            }
            let existing: Option<String> = conn
                .query_row(
                    "SELECT id FROM tags WHERE name = ?1",
                    params![clean],
                    |r| r.get(0),
                )
                .optional()?;
            let tag_id = match existing {
                Some(id) => id,
                None => {
                    let id = Uuid::new_v4().to_string();
                    conn.execute(
                        "INSERT INTO tags (id, name) VALUES (?1, ?2)",
                        params![id, clean],
                    )?;
                    id
                }
            };
            conn.execute(
                "INSERT OR IGNORE INTO snippet_tags (snippet_id, tag_id) VALUES (?1, ?2)",
                params![snippet_id, tag_id],
            )?;
        }
        Ok(())
    }

    fn row_to_snippet(row: &rusqlite::Row<'_>) -> rusqlite::Result<Snippet> {
        let triggers_json: String = row.get(3)?;
        let triggers: Vec<String> = serde_json::from_str(&triggers_json).unwrap_or_default();
        let trigger_mode_str: String = row.get(4)?;
        let body_type_str: String = row.get(6)?;
        Ok(Snippet {
            id: row.get(0)?,
            folder_id: row.get(1)?,
            label: row.get(2)?,
            triggers,
            trigger_mode: TriggerMode::from_str(&trigger_mode_str),
            body: row.get(5)?,
            body_type: BodyType::from_str(&body_type_str),
            propagate_case: row.get::<_, i64>(7)? != 0,
            enabled: row.get::<_, i64>(8)? != 0,
            allow_shell: row.get::<_, i64>(9)? != 0,
            allow_http: row.get::<_, i64>(10)? != 0,
            app_profile_id: row.get(11)?,
            notes: row.get(12)?,
            tags: Vec::new(),
            usage_count: row.get(13)?,
            created_at: row.get(14)?,
            updated_at: row.get(15)?,
        })
    }

    pub fn list_snippets(&self) -> DbResult<Vec<Snippet>> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let mut tags_map = Self::fetch_tags_map(&conn)?;
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, label, triggers_json, trigger_mode, body, body_type,
                    propagate_case, enabled, allow_shell, allow_http, app_profile_id,
                    notes, usage_count, created_at, updated_at
             FROM snippets
             ORDER BY updated_at DESC, label ASC",
        )?;
        let rows = stmt.query_map([], Self::row_to_snippet)?;
        let mut out = Vec::new();
        for item in rows {
            let mut s = item?;
            s.tags = tags_map.remove(&s.id).unwrap_or_default();
            out.push(s);
        }
        Ok(out)
    }

    pub fn get_snippet(&self, id: &str) -> DbResult<Snippet> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let mut tags_map = Self::fetch_tags_map(&conn)?;
        let mut s = conn
            .query_row(
                "SELECT id, folder_id, label, triggers_json, trigger_mode, body, body_type,
                        propagate_case, enabled, allow_shell, allow_http, app_profile_id,
                        notes, usage_count, created_at, updated_at
                 FROM snippets WHERE id = ?1",
                params![id],
                Self::row_to_snippet,
            )
            .optional()?
            .ok_or_else(|| DbError::NotFound(format!("snippet {id}")))?;
        s.tags = tags_map.remove(&s.id).unwrap_or_default();
        Ok(s)
    }

    pub fn save_snippet(&self, input: SnippetInput) -> DbResult<Snippet> {
        let mut conn = self.conn.lock().expect("db lock poisoned");
        let tx = conn.transaction()?;
        let now = Utc::now().to_rfc3339();
        let triggers: Vec<String> = input
            .triggers
            .into_iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        let triggers_json = serde_json::to_string(&triggers)?;

        let id = if let Some(existing_id) = input.id.filter(|s| !s.is_empty()) {
            let prev: Option<(String, String)> = tx
                .query_row(
                    "SELECT body, triggers_json FROM snippets WHERE id = ?1",
                    params![existing_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;

            if let Some((prev_body, prev_triggers)) = prev {
                if prev_body != input.body || prev_triggers != triggers_json {
                    let ver_id = Uuid::new_v4().to_string();
                    tx.execute(
                        "INSERT INTO snippet_versions (id, snippet_id, body, triggers_json, saved_at)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![ver_id, existing_id, prev_body, prev_triggers, now],
                    )?;
                }
                tx.execute(
                    "UPDATE snippets SET
                        folder_id = ?2, label = ?3, triggers_json = ?4, trigger_mode = ?5,
                        body = ?6, body_type = ?7, propagate_case = ?8, enabled = ?9,
                        allow_shell = ?10, allow_http = ?11, app_profile_id = ?12,
                        notes = ?13, updated_at = ?14
                     WHERE id = ?1",
                    params![
                        existing_id,
                        input.folder_id,
                        input.label,
                        triggers_json,
                        input.trigger_mode.as_str(),
                        input.body,
                        input.body_type.as_str(),
                        i64::from(input.propagate_case),
                        i64::from(input.enabled),
                        i64::from(input.allow_shell),
                        i64::from(input.allow_http),
                        input.app_profile_id,
                        input.notes,
                        now
                    ],
                )?;
            } else {
                tx.execute(
                    "INSERT INTO snippets (
                        id, folder_id, label, triggers_json, trigger_mode, body, body_type,
                        propagate_case, enabled, allow_shell, allow_http, app_profile_id,
                        notes, usage_count, created_at, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 0, ?14, ?14)",
                    params![
                        existing_id,
                        input.folder_id,
                        input.label,
                        triggers_json,
                        input.trigger_mode.as_str(),
                        input.body,
                        input.body_type.as_str(),
                        i64::from(input.propagate_case),
                        i64::from(input.enabled),
                        i64::from(input.allow_shell),
                        i64::from(input.allow_http),
                        input.app_profile_id,
                        input.notes,
                        now
                    ],
                )?;
            }
            existing_id
        } else {
            let new_id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO snippets (
                    id, folder_id, label, triggers_json, trigger_mode, body, body_type,
                    propagate_case, enabled, allow_shell, allow_http, app_profile_id,
                    notes, usage_count, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 0, ?14, ?14)",
                params![
                    new_id,
                    input.folder_id,
                    input.label,
                    triggers_json,
                    input.trigger_mode.as_str(),
                    input.body,
                    input.body_type.as_str(),
                    i64::from(input.propagate_case),
                    i64::from(input.enabled),
                    i64::from(input.allow_shell),
                    i64::from(input.allow_http),
                    input.app_profile_id,
                    input.notes,
                    now
                ],
            )?;
            new_id
        };

        Self::sync_snippet_tags(&tx, &id, &input.tags)?;
        tx.commit()?;
        drop(conn);
        self.get_snippet(&id)
    }

    pub fn delete_snippet(&self, id: &str) -> DbResult<()> {
        let conn = self.conn.lock().expect("db lock poisoned");
        conn.execute("DELETE FROM snippets WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn toggle_snippet(&self, id: &str, enabled: bool) -> DbResult<Snippet> {
        {
            let conn = self.conn.lock().expect("db lock poisoned");
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "UPDATE snippets SET enabled = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, i64::from(enabled), now],
            )?;
        }
        self.get_snippet(id)
    }

    pub fn get_snippet_versions(&self, snippet_id: &str) -> DbResult<Vec<SnippetVersion>> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, snippet_id, body, triggers_json, saved_at
             FROM snippet_versions
             WHERE snippet_id = ?1
             ORDER BY saved_at DESC
             LIMIT 25",
        )?;
        let rows = stmt.query_map(params![snippet_id], |row| {
            let triggers_json: String = row.get(3)?;
            Ok(SnippetVersion {
                id: row.get(0)?,
                snippet_id: row.get(1)?,
                body: row.get(2)?,
                triggers: serde_json::from_str(&triggers_json).unwrap_or_default(),
                saved_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn restore_snippet_version(&self, version_id: &str) -> DbResult<Snippet> {
        let (snippet_id, body, triggers_json): (String, String, String) = {
            let conn = self.conn.lock().expect("db lock poisoned");
            conn.query_row(
                "SELECT snippet_id, body, triggers_json FROM snippet_versions WHERE id = ?1",
                params![version_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| DbError::NotFound(format!("version {version_id}")))?
        };
        let current = self.get_snippet(&snippet_id)?;
        let triggers: Vec<String> = serde_json::from_str(&triggers_json).unwrap_or_default();
        self.save_snippet(SnippetInput {
            id: Some(current.id),
            folder_id: current.folder_id,
            label: current.label,
            triggers,
            trigger_mode: current.trigger_mode,
            body,
            body_type: current.body_type,
            propagate_case: current.propagate_case,
            enabled: current.enabled,
            allow_shell: current.allow_shell,
            allow_http: current.allow_http,
            app_profile_id: current.app_profile_id,
            notes: current.notes,
            tags: current.tags,
        })
    }

    pub fn search_snippets(&self, query: &str, limit: usize) -> DbResult<Vec<Snippet>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            let mut all = self.list_snippets()?;
            all.retain(|s| s.enabled);
            all.truncate(limit);
            return Ok(all);
        }

        let conn = self.conn.lock().expect("db lock poisoned");
        let mut tags_map = Self::fetch_tags_map(&conn)?;
        // FTS5 prefix tokens + LIKE fallback for symbols such as ";date"
        let tokens: Vec<String> = trimmed
            .split_whitespace()
            .filter_map(|tok| {
                let cleaned: String = tok
                    .chars()
                    .filter(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if cleaned.is_empty() {
                    None
                } else {
                    Some(format!("{cleaned}*"))
                }
            })
            .collect();

        let mut results: Vec<Snippet> = Vec::new();
        if !tokens.is_empty() {
            let fts_query = tokens.join(" ");
            let mut stmt = conn.prepare(
                "SELECT s.id, s.folder_id, s.label, s.triggers_json, s.trigger_mode, s.body, s.body_type,
                        s.propagate_case, s.enabled, s.allow_shell, s.allow_http, s.app_profile_id,
                        s.notes, s.usage_count, s.created_at, s.updated_at
                 FROM snippets_fts f
                 JOIN snippets s ON s.id = f.snippet_id
                 WHERE snippets_fts MATCH ?1 AND s.enabled = 1
                 ORDER BY bm25(snippets_fts), s.usage_count DESC
                 LIMIT ?2",
            )?;
            if let Ok(rows) = stmt.query_map(params![fts_query, limit as i64], Self::row_to_snippet)
            {
                for item in rows {
                    let mut s = item?;
                    s.tags = tags_map.remove(&s.id).unwrap_or_default();
                    results.push(s);
                }
            };
        }

        if results.len() < limit {
            let pattern = format!("%{}%", trimmed.to_lowercase());
            let mut stmt = conn.prepare(
                "SELECT id, folder_id, label, triggers_json, trigger_mode, body, body_type,
                        propagate_case, enabled, allow_shell, allow_http, app_profile_id,
                        notes, usage_count, created_at, updated_at
                 FROM snippets
                 WHERE enabled = 1 AND (
                     LOWER(label) LIKE ?1 OR LOWER(triggers_json) LIKE ?1 OR LOWER(body) LIKE ?1 OR LOWER(notes) LIKE ?1
                 )
                 ORDER BY usage_count DESC, updated_at DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![pattern, limit as i64], Self::row_to_snippet)?;
            for item in rows {
                let mut s = item?;
                if !results.iter().any(|existing| existing.id == s.id) {
                    s.tags = tags_map.remove(&s.id).unwrap_or_default();
                    results.push(s);
                    if results.len() >= limit {
                        break;
                    }
                }
            }
        }

        Ok(results)
    }

    pub fn list_app_profiles(&self) -> DbResult<Vec<AppProfile>> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, mode, exe_patterns_json, title_regex, paste_chord, enabled
             FROM app_profiles ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let mode_str: String = row.get(2)?;
            let exe_json: String = row.get(3)?;
            let chord_str: String = row.get(5)?;
            Ok(AppProfile {
                id: row.get(0)?,
                name: row.get(1)?,
                mode: ProfileMode::from_str(&mode_str),
                exe_patterns: serde_json::from_str(&exe_json).unwrap_or_default(),
                title_regex: row.get(4)?,
                paste_chord: PasteChord::from_str(&chord_str),
                enabled: row.get::<_, i64>(6)? != 0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn save_app_profile(&self, input: AppProfileInput) -> DbResult<AppProfile> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let id = input
            .id
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let exe_patterns: Vec<String> = input
            .exe_patterns
            .into_iter()
            .map(|p| p.trim().to_lowercase())
            .filter(|p| !p.is_empty())
            .collect();
        let exe_json = serde_json::to_string(&exe_patterns)?;
        conn.execute(
            "INSERT INTO app_profiles (id, name, mode, exe_patterns_json, title_regex, paste_chord, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               mode = excluded.mode,
               exe_patterns_json = excluded.exe_patterns_json,
               title_regex = excluded.title_regex,
               paste_chord = excluded.paste_chord,
               enabled = excluded.enabled",
            params![
                id,
                input.name,
                input.mode.as_str(),
                exe_json,
                input.title_regex,
                input.paste_chord.as_str(),
                i64::from(input.enabled)
            ],
        )?;
        Ok(AppProfile {
            id,
            name: input.name,
            mode: input.mode,
            exe_patterns,
            title_regex: input.title_regex,
            paste_chord: input.paste_chord,
            enabled: input.enabled,
        })
    }

    pub fn delete_app_profile(&self, id: &str) -> DbResult<()> {
        let conn = self.conn.lock().expect("db lock poisoned");
        conn.execute("DELETE FROM app_profiles WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_settings(&self) -> DbResult<AppSettings> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let json: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match json {
            Some(raw) => Ok(serde_json::from_str(&raw).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> DbResult<()> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let raw = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO settings (key, value_json) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![raw],
        )?;
        Ok(())
    }

    pub fn record_expansion(
        &self,
        snippet_id: &str,
        trigger_used: &str,
        app_exe: &str,
        chars_saved: i64,
    ) -> DbResult<()> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let now = Utc::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO expansion_events (id, snippet_id, trigger_used, app_exe, chars_saved, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, snippet_id, trigger_used, app_exe, chars_saved.max(0), now],
        )?;
        conn.execute(
            "UPDATE snippets SET usage_count = usage_count + 1 WHERE id = ?1",
            params![snippet_id],
        )?;
        Ok(())
    }

    pub fn get_analytics(&self, days: i64) -> DbResult<AnalyticsSummary> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let cutoff = (Utc::now() - chrono::Duration::days(days.max(1))).to_rfc3339();

        let (total_expansions, total_chars_saved): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(chars_saved), 0)
             FROM expansion_events WHERE created_at >= ?1",
            params![cutoff],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        let active_snippets: i64 =
            conn.query_row("SELECT COUNT(*) FROM snippets WHERE enabled = 1", [], |r| {
                r.get(0)
            })?;

        let mut daily_stmt = conn.prepare(
            "SELECT substr(created_at, 1, 10) as day, COUNT(*), COALESCE(SUM(chars_saved), 0)
             FROM expansion_events
             WHERE created_at >= ?1
             GROUP BY day
             ORDER BY day ASC",
        )?;
        let daily = daily_stmt
            .query_map(params![cutoff], |r| {
                Ok(DailyPoint {
                    day: r.get(0)?,
                    expansions: r.get(1)?,
                    chars_saved: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut top_sn_stmt = conn.prepare(
            "SELECT e.snippet_id, COALESCE(s.label, e.trigger_used), e.trigger_used, COUNT(*) as c, COALESCE(SUM(e.chars_saved), 0)
             FROM expansion_events e
             LEFT JOIN snippets s ON s.id = e.snippet_id
             WHERE e.created_at >= ?1
             GROUP BY e.snippet_id
             ORDER BY c DESC
             LIMIT 8",
        )?;
        let top_snippets = top_sn_stmt
            .query_map(params![cutoff], |r| {
                Ok(TopSnippetStat {
                    snippet_id: r.get(0)?,
                    label: r.get(1)?,
                    trigger: r.get(2)?,
                    count: r.get(3)?,
                    chars_saved: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut top_app_stmt = conn.prepare(
            "SELECT app_exe, COUNT(*) as c, COALESCE(SUM(chars_saved), 0)
             FROM expansion_events
             WHERE created_at >= ?1
             GROUP BY app_exe
             ORDER BY c DESC
             LIMIT 8",
        )?;
        let top_apps = top_app_stmt
            .query_map(params![cutoff], |r| {
                Ok(TopAppStat {
                    app_exe: r.get(0)?,
                    count: r.get(1)?,
                    chars_saved: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        // ~200 chars/minute average typing speed
        let estimated_minutes_saved = (total_chars_saved as f64) / 200.0;

        Ok(AnalyticsSummary {
            total_expansions,
            total_chars_saved,
            estimated_minutes_saved,
            active_snippets,
            daily,
            top_snippets,
            top_apps,
        })
    }

    pub fn upsert_phrase_suggestion(&self, phrase: &str, occurrences: i64) -> DbResult<()> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let now = Utc::now().to_rfc3339();
        let existing: Option<(String, String)> = conn
            .query_row(
                "SELECT id, status FROM phrase_suggestions WHERE phrase = ?1",
                params![phrase],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match existing {
            Some((id, status)) => {
                if status == "pending" {
                    conn.execute(
                        "UPDATE phrase_suggestions SET occurrences = MAX(occurrences, ?2), last_seen_at = ?3 WHERE id = ?1",
                        params![id, occurrences, now],
                    )?;
                }
            }
            None => {
                let id = Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO phrase_suggestions (id, phrase, occurrences, status, last_seen_at)
                     VALUES (?1, ?2, ?3, 'pending', ?4)",
                    params![id, phrase, occurrences, now],
                )?;
            }
        }
        Ok(())
    }

    pub fn list_suggestions(&self) -> DbResult<Vec<PhraseSuggestion>> {
        let conn = self.conn.lock().expect("db lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, phrase, occurrences, status, last_seen_at
             FROM phrase_suggestions
             WHERE status = 'pending'
             ORDER BY occurrences DESC, last_seen_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let status_str: String = r.get(3)?;
            Ok(PhraseSuggestion {
                id: r.get(0)?,
                phrase: r.get(1)?,
                occurrences: r.get(2)?,
                status: SuggestionStatus::from_str(&status_str),
                last_seen_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn accept_suggestion(&self, id: &str, trigger: &str, label: Option<String>) -> DbResult<Snippet> {
        let phrase: String = {
            let conn = self.conn.lock().expect("db lock poisoned");
            let p: String = conn
                .query_row(
                    "SELECT phrase FROM phrase_suggestions WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| DbError::NotFound(format!("suggestion {id}")))?;
            conn.execute(
                "UPDATE phrase_suggestions SET status = 'accepted' WHERE id = ?1",
                params![id],
            )?;
            p
        };

        let snippet_label = label.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| {
            let preview: String = phrase.chars().take(32).collect();
            if phrase.chars().count() > 32 {
                format!("{preview}…")
            } else {
                preview
            }
        });

        self.save_snippet(SnippetInput {
            id: None,
            folder_id: Some("folder-general".to_string()),
            label: snippet_label,
            triggers: vec![trigger.to_string()],
            trigger_mode: TriggerMode::Instant,
            body: phrase,
            body_type: BodyType::Plain,
            propagate_case: false,
            enabled: true,
            allow_shell: false,
            allow_http: false,
            app_profile_id: None,
            notes: "Created from Smart Suggestion.".into(),
            tags: vec!["suggested".into()],
        })
    }

    pub fn dismiss_suggestion(&self, id: &str) -> DbResult<()> {
        let conn = self.conn.lock().expect("db lock poisoned");
        conn.execute(
            "UPDATE phrase_suggestions SET status = 'dismissed' WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_and_searches_fts5() {
        let db = Database::open_in_memory().expect("open in memory");
        let snippets = db.list_snippets().expect("list snippets");
        assert!(snippets.len() >= 6);

        let hits = db.search_snippets("shrug", 10).expect("search shrug");
        assert!(hits.iter().any(|s| s.triggers.contains(&";shrug".to_string())));

        let symbol_hits = db.search_snippets(";date", 10).expect("search ;date");
        assert!(symbol_hits.iter().any(|s| s.triggers.contains(&";date".to_string())));
    }

    #[test]
    fn saves_snippet_versions_and_restores() {
        let db = Database::open_in_memory().expect("open in memory");
        let created = db
            .save_snippet(SnippetInput {
                id: None,
                folder_id: None,
                label: "Versioned".into(),
                triggers: vec![";ver".into()],
                trigger_mode: TriggerMode::Instant,
                body: "v1 body".into(),
                body_type: BodyType::Plain,
                propagate_case: false,
                enabled: true,
                allow_shell: false,
                allow_http: false,
                app_profile_id: None,
                notes: "".into(),
                tags: vec!["test".into()],
            })
            .expect("create");

        db.save_snippet(SnippetInput {
            id: Some(created.id.clone()),
            folder_id: created.folder_id.clone(),
            label: created.label.clone(),
            triggers: created.triggers.clone(),
            trigger_mode: created.trigger_mode,
            body: "v2 body".into(),
            body_type: created.body_type,
            propagate_case: false,
            enabled: true,
            allow_shell: false,
            allow_http: false,
            app_profile_id: None,
            notes: "".into(),
            tags: created.tags.clone(),
        })
        .expect("update");

        let versions = db.get_snippet_versions(&created.id).expect("versions");
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].body, "v1 body");

        let restored = db
            .restore_snippet_version(&versions[0].id)
            .expect("restore");
        assert_eq!(restored.body, "v1 body");
    }

    #[test]
    fn records_analytics_and_suggestions() {
        let db = Database::open_in_memory().expect("open in memory");
        let snippets = db.list_snippets().expect("list");
        db.record_expansion(&snippets[0].id, ";date", "notepad.exe", 10)
            .expect("record");
        let analytics = db.get_analytics(30).expect("analytics");
        assert_eq!(analytics.total_expansions, 1);
        assert_eq!(analytics.total_chars_saved, 10);

        db.upsert_phrase_suggestion("Please find the attached report.", 4)
            .expect("upsert");
        let pending = db.list_suggestions().expect("list suggestions");
        assert_eq!(pending.len(), 1);
        let created = db
            .accept_suggestion(&pending[0].id, ";report", None)
            .expect("accept");
        assert_eq!(created.triggers, vec![";report".to_string()]);
        assert!(db.list_suggestions().expect("after accept").is_empty());
    }
}
