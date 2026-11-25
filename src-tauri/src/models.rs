use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerMode {
    Instant,
    Word,
    Regex,
}

impl TriggerMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            TriggerMode::Instant => "instant",
            TriggerMode::Word => "word",
            TriggerMode::Regex => "regex",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "word" => TriggerMode::Word,
            "regex" => TriggerMode::Regex,
            _ => TriggerMode::Instant,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyType {
    Plain,
    Markdown,
    Html,
    Image,
}

impl BodyType {
    pub fn as_str(&self) -> &'static str {
        match self {
            BodyType::Plain => "plain",
            BodyType::Markdown => "markdown",
            BodyType::Html => "html",
            BodyType::Image => "image",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "markdown" => BodyType::Markdown,
            "html" => BodyType::Html,
            "image" => BodyType::Image,
            _ => BodyType::Plain,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileMode {
    Allow,
    Deny,
}

impl ProfileMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProfileMode::Allow => "allow",
            ProfileMode::Deny => "deny",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "allow" => ProfileMode::Allow,
            _ => ProfileMode::Deny,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteChord {
    Auto,
    CtrlV,
    ShiftInsert,
    CtrlShiftV,
    Unicode,
}

impl PasteChord {
    pub fn as_str(&self) -> &'static str {
        match self {
            PasteChord::Auto => "auto",
            PasteChord::CtrlV => "ctrl_v",
            PasteChord::ShiftInsert => "shift_insert",
            PasteChord::CtrlShiftV => "ctrl_shift_v",
            PasteChord::Unicode => "unicode",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "ctrl_v" => PasteChord::CtrlV,
            "shift_insert" => PasteChord::ShiftInsert,
            "ctrl_shift_v" => PasteChord::CtrlShiftV,
            "unicode" => PasteChord::Unicode,
            _ => PasteChord::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub parent_id: Option<String>,
    pub sort_order: i64,
    pub app_profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderInput {
    pub id: Option<String>,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub parent_id: Option<String>,
    pub sort_order: i64,
    pub app_profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snippet {
    pub id: String,
    pub folder_id: Option<String>,
    pub label: String,
    pub triggers: Vec<String>,
    pub trigger_mode: TriggerMode,
    pub body: String,
    pub body_type: BodyType,
    pub propagate_case: bool,
    pub enabled: bool,
    pub allow_shell: bool,
    pub allow_http: bool,
    pub app_profile_id: Option<String>,
    pub notes: String,
    pub tags: Vec<String>,
    pub usage_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetInput {
    pub id: Option<String>,
    pub folder_id: Option<String>,
    pub label: String,
    pub triggers: Vec<String>,
    pub trigger_mode: TriggerMode,
    pub body: String,
    pub body_type: BodyType,
    pub propagate_case: bool,
    pub enabled: bool,
    pub allow_shell: bool,
    pub allow_http: bool,
    pub app_profile_id: Option<String>,
    pub notes: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppProfile {
    pub id: String,
    pub name: String,
    pub mode: ProfileMode,
    pub exe_patterns: Vec<String>,
    pub title_regex: Option<String>,
    pub paste_chord: PasteChord,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppProfileInput {
    pub id: Option<String>,
    pub name: String,
    pub mode: ProfileMode,
    pub exe_patterns: Vec<String>,
    pub title_regex: Option<String>,
    pub paste_chord: PasteChord,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetVersion {
    pub id: String,
    pub snippet_id: String,
    pub body: String,
    pub triggers: Vec<String>,
    pub saved_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    DuplicateTrigger,
    PrefixShadow,
    InvalidRegex,
    CircularSnippet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictIssue {
    pub kind: ConflictKind,
    pub snippet_id: String,
    pub snippet_label: String,
    pub other_snippet_id: Option<String>,
    pub other_snippet_label: Option<String>,
    pub trigger: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyPoint {
    pub day: String,
    pub expansions: i64,
    pub chars_saved: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopSnippetStat {
    pub snippet_id: String,
    pub label: String,
    pub trigger: String,
    pub count: i64,
    pub chars_saved: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopAppStat {
    pub app_exe: String,
    pub count: i64,
    pub chars_saved: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsSummary {
    pub total_expansions: i64,
    pub total_chars_saved: i64,
    pub estimated_minutes_saved: f64,
    pub active_snippets: i64,
    pub daily: Vec<DailyPoint>,
    pub top_snippets: Vec<TopSnippetStat>,
    pub top_apps: Vec<TopAppStat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionStatus {
    Pending,
    Accepted,
    Dismissed,
}

impl SuggestionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            SuggestionStatus::Pending => "pending",
            SuggestionStatus::Accepted => "accepted",
            SuggestionStatus::Dismissed => "dismissed",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "accepted" => SuggestionStatus::Accepted,
            "dismissed" => SuggestionStatus::Dismissed,
            _ => SuggestionStatus::Pending,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhraseSuggestion {
    pub id: String,
    pub phrase: String,
    pub occurrences: i64,
    pub status: SuggestionStatus,
    pub last_seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub palette_hotkey: String,
    pub pause_hotkey: String,
    pub launch_at_login: bool,
    pub minimize_to_tray: bool,
    pub unicode_threshold: usize,
    pub paste_settle_ms: u64,
    pub backspace_undo: bool,
    pub undo_window_secs: u64,
    pub allow_shell: bool,
    pub allow_http: bool,
    pub smart_suggestions_enabled: bool,
    pub suggestion_threshold: i64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            palette_hotkey: "Alt+Space".to_string(),
            pause_hotkey: "Ctrl+Alt+Shift+P".to_string(),
            launch_at_login: false,
            minimize_to_tray: true,
            unicode_threshold: 40,
            paste_settle_ms: 120,
            backspace_undo: true,
            undo_window_secs: 5,
            allow_shell: false,
            allow_http: false,
            smart_suggestions_enabled: true,
            suggestion_threshold: 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormFieldType {
    Text,
    Multiline,
    Select,
    Checkbox,
    Date,
    Number,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormFieldSpec {
    pub name: String,
    pub label: String,
    pub field_type: FormFieldType,
    pub default_value: String,
    pub options: Vec<String>,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormRequestPayload {
    pub request_id: String,
    pub snippet_id: String,
    pub snippet_label: String,
    pub trigger_used: String,
    pub body_template: String,
    pub body_type: BodyType,
    pub fields: Vec<FormFieldSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewResult {
    pub rendered_plain: String,
    pub rendered_html: Option<String>,
    pub cursor_offset: Option<usize>,
    pub form_fields: Vec<FormFieldSpec>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxResponse {
    pub matched: bool,
    pub trigger_used: Option<String>,
    pub snippet_label: Option<String>,
    pub output_text: String,
    pub cursor_offset: Option<usize>,
    pub form_fields: Vec<FormFieldSpec>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub paused: bool,
    pub hook_active: bool,
    pub active_triggers: usize,
    pub total_snippets: usize,
    pub conflicts_count: usize,
    pub pending_suggestions: usize,
    pub last_expansion_trigger: Option<String>,
    pub last_app_exe: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormSubmitInput {
    pub request_id: String,
    pub values: HashMap<String, String>,
}
