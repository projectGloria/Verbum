export type TriggerMode = "instant" | "word" | "regex";
export type BodyType = "plain" | "markdown" | "html" | "image";
export type ProfileMode = "allow" | "deny";
export type PasteChord = "auto" | "ctrl_v" | "shift_insert" | "ctrl_shift_v" | "unicode";
export type ConflictKind =
  | "duplicate_trigger"
  | "prefix_shadow"
  | "invalid_regex"
  | "circular_snippet";
export type FormFieldType =
  | "text"
  | "multiline"
  | "select"
  | "checkbox"
  | "date"
  | "number";

export interface Folder {
  id: string;
  name: string;
  icon: string;
  color: string;
  parent_id: string | null;
  sort_order: number;
  app_profile_id: string | null;
}

export interface FolderInput {
  id: string | null;
  name: string;
  icon: string;
  color: string;
  parent_id: string | null;
  sort_order: number;
  app_profile_id: string | null;
}

export interface Snippet {
  id: string;
  folder_id: string | null;
  label: string;
  triggers: string[];
  trigger_mode: TriggerMode;
  body: string;
  body_type: BodyType;
  propagate_case: boolean;
  enabled: boolean;
  allow_shell: boolean;
  allow_http: boolean;
  app_profile_id: string | null;
  notes: string;
  tags: string[];
  usage_count: number;
  created_at: string;
  updated_at: string;
}

export interface SnippetInput {
  id: string | null;
  folder_id: string | null;
  label: string;
  triggers: string[];
  trigger_mode: TriggerMode;
  body: string;
  body_type: BodyType;
  propagate_case: boolean;
  enabled: boolean;
  allow_shell: boolean;
  allow_http: boolean;
  app_profile_id: string | null;
  notes: string;
  tags: string[];
}

export interface AppProfile {
  id: string;
  name: string;
  mode: ProfileMode;
  exe_patterns: string[];
  title_regex: string | null;
  paste_chord: PasteChord;
  enabled: boolean;
}

export interface AppProfileInput {
  id: string | null;
  name: string;
  mode: ProfileMode;
  exe_patterns: string[];
  title_regex: string | null;
  paste_chord: PasteChord;
  enabled: boolean;
}

export interface SnippetVersion {
  id: string;
  snippet_id: string;
  body: string;
  triggers: string[];
  saved_at: string;
}

export interface ConflictIssue {
  kind: ConflictKind;
  snippet_id: string;
  snippet_label: string;
  other_snippet_id: string | null;
  other_snippet_label: string | null;
  trigger: string;
  message: string;
}

export interface DailyPoint {
  day: string;
  expansions: number;
  chars_saved: number;
}

export interface TopSnippetStat {
  snippet_id: string;
  label: string;
  trigger: string;
  count: number;
  chars_saved: number;
}

export interface TopAppStat {
  app_exe: string;
  count: number;
  chars_saved: number;
}

export interface AnalyticsSummary {
  total_expansions: number;
  total_chars_saved: number;
  estimated_minutes_saved: number;
  active_snippets: number;
  daily: DailyPoint[];
  top_snippets: TopSnippetStat[];
  top_apps: TopAppStat[];
}

export interface PhraseSuggestion {
  id: string;
  phrase: string;
  occurrences: number;
  status: "pending" | "accepted" | "dismissed";
  last_seen_at: string;
}

export interface AppSettings {
  palette_hotkey: string;
  pause_hotkey: string;
  launch_at_login: boolean;
  minimize_to_tray: boolean;
  unicode_threshold: number;
  paste_settle_ms: number;
  backspace_undo: boolean;
  undo_window_secs: number;
  allow_shell: boolean;
  allow_http: boolean;
  smart_suggestions_enabled: boolean;
  suggestion_threshold: number;
}

export interface ImportReport {
  imported: number;
  skipped: number;
  warnings: string[];
}

export interface FormFieldSpec {
  name: string;
  label: string;
  field_type: FormFieldType;
  default_value: string;
  options: string[];
  required: boolean;
}

export interface FormRequestPayload {
  request_id: string;
  snippet_id: string;
  snippet_label: string;
  trigger_used: string;
  body_template: string;
  body_type: BodyType;
  fields: FormFieldSpec[];
}

export interface PreviewResult {
  rendered_plain: string;
  rendered_html: string | null;
  cursor_offset: number | null;
  form_fields: FormFieldSpec[];
  warnings: string[];
}

export interface SandboxResponse {
  matched: boolean;
  trigger_used: string | null;
  snippet_label: string | null;
  output_text: string;
  cursor_offset: number | null;
  form_fields: FormFieldSpec[];
  warnings: string[];
}

export interface EngineStatus {
  paused: boolean;
  hook_active: boolean;
  active_triggers: number;
  total_snippets: number;
  conflicts_count: number;
  pending_suggestions: number;
  last_expansion_trigger: string | null;
  last_app_exe: string | null;
}
