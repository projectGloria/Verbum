use crate::engine::conflicts::analyze_conflicts;
use crate::engine::resolver::{preview_snippet as resolve_preview, ResolveContext};
use crate::engine::worker::EngineHandle;
use crate::interop::yaml::{
    export_verbum_pack, folder_to_input, import_espanso_yaml, parse_verbum_pack,
    profile_to_input, snippet_to_input,
};
use crate::models::{
    AnalyticsSummary, AppProfile, AppProfileInput, AppSettings, BodyType, ConflictIssue,
    EngineStatus, Folder, FolderInput, FormSubmitInput, ImportReport, PhraseSuggestion,
    PreviewResult, SandboxResponse, Snippet, SnippetInput, SnippetVersion, TriggerMode,
};
use crate::platform::{set_launch_at_login, ActiveAppContext};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub engine: EngineHandle,
    pub data_dir: PathBuf,
}

#[tauri::command]
pub fn list_folders(state: State<'_, AppState>) -> Result<Vec<Folder>, String> {
    state.engine.db.list_folders().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_folder(state: State<'_, AppState>, input: FolderInput) -> Result<Folder, String> {
    state
        .engine
        .db
        .save_folder(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_folder(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .engine
        .db
        .delete_folder(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_snippets(state: State<'_, AppState>) -> Result<Vec<Snippet>, String> {
    state.engine.db.list_snippets().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_snippet(state: State<'_, AppState>, id: String) -> Result<Snippet, String> {
    state.engine.db.get_snippet(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_snippet(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SnippetInput,
) -> Result<Snippet, String> {
    let saved = state
        .engine
        .db
        .save_snippet(input)
        .map_err(|e| e.to_string())?;
    state.engine.reload_index()?;
    let _ = app.emit("engine:status-changed", state.engine.status());
    Ok(saved)
}

#[tauri::command]
pub fn delete_snippet(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    state
        .engine
        .db
        .delete_snippet(&id)
        .map_err(|e| e.to_string())?;
    state.engine.reload_index()?;
    let _ = app.emit("engine:status-changed", state.engine.status());
    Ok(())
}

#[tauri::command]
pub fn toggle_snippet(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<Snippet, String> {
    let updated = state
        .engine
        .db
        .toggle_snippet(&id, enabled)
        .map_err(|e| e.to_string())?;
    state.engine.reload_index()?;
    let _ = app.emit("engine:status-changed", state.engine.status());
    Ok(updated)
}

#[tauri::command]
pub fn search_snippets(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<Snippet>, String> {
    state
        .engine
        .db
        .search_snippets(&query, limit.unwrap_or(30))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_snippet_versions(
    state: State<'_, AppState>,
    snippet_id: String,
) -> Result<Vec<SnippetVersion>, String> {
    state
        .engine
        .db
        .get_snippet_versions(&snippet_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn restore_snippet_version(
    app: AppHandle,
    state: State<'_, AppState>,
    version_id: String,
) -> Result<Snippet, String> {
    let restored = state
        .engine
        .db
        .restore_snippet_version(&version_id)
        .map_err(|e| e.to_string())?;
    state.engine.reload_index()?;
    let _ = app.emit("engine:status-changed", state.engine.status());
    Ok(restored)
}

#[tauri::command]
pub fn get_conflicts(state: State<'_, AppState>) -> Result<Vec<ConflictIssue>, String> {
    let snippets = state.engine.db.list_snippets().map_err(|e| e.to_string())?;
    let profiles = state
        .engine
        .db
        .list_app_profiles()
        .map_err(|e| e.to_string())?;
    Ok(analyze_conflicts(&snippets, &profiles))
}

#[tauri::command]
pub fn list_app_profiles(state: State<'_, AppState>) -> Result<Vec<AppProfile>, String> {
    state
        .engine
        .db
        .list_app_profiles()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_app_profile(
    state: State<'_, AppState>,
    input: AppProfileInput,
) -> Result<AppProfile, String> {
    let saved = state
        .engine
        .db
        .save_app_profile(input)
        .map_err(|e| e.to_string())?;
    state.engine.reload_index()?;
    Ok(saved)
}

#[tauri::command]
pub fn delete_app_profile(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .engine
        .db
        .delete_app_profile(&id)
        .map_err(|e| e.to_string())?;
    state.engine.reload_index()?;
    Ok(())
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.engine.db.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    set_launch_at_login(settings.launch_at_login)?;
    state
        .engine
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    state.engine.reload_settings()?;
    Ok(())
}

#[tauri::command]
pub fn get_engine_status(state: State<'_, AppState>) -> Result<EngineStatus, String> {
    Ok(state.engine.status())
}

#[tauri::command]
pub fn set_engine_paused(
    app: AppHandle,
    state: State<'_, AppState>,
    paused: bool,
) -> Result<EngineStatus, String> {
    state.engine.paused.store(paused, Ordering::Release);
    let status = state.engine.status();
    let _ = app.emit("engine:status-changed", status.clone());
    Ok(status)
}

#[tauri::command]
pub fn preview_snippet(
    state: State<'_, AppState>,
    body: String,
    body_type: BodyType,
    allow_shell: Option<bool>,
    allow_http: Option<bool>,
    form_values: Option<HashMap<String, String>>,
) -> Result<PreviewResult, String> {
    let settings = state.engine.settings.read().expect("settings").clone();
    let clip = state.engine.clipboard_snapshot_vec();
    let lookup = state
        .engine
        .index
        .read()
        .expect("index")
        .trigger_lookup
        .clone();
    let app_ctx = ActiveAppContext {
        hwnd: 0,
        exe_name: "verbum-preview.exe".into(),
        window_title: "Snippet Preview".into(),
        class_name: "".into(),
    };
    let dummy_snippet = Snippet {
        id: "__preview__".into(),
        folder_id: None,
        label: "Preview".into(),
        triggers: vec![],
        trigger_mode: TriggerMode::Instant,
        body,
        body_type,
        propagate_case: false,
        enabled: true,
        allow_shell: allow_shell.unwrap_or(false),
        allow_http: allow_http.unwrap_or(false),
        app_profile_id: None,
        notes: "".into(),
        tags: vec![],
        usage_count: 0,
        created_at: "".into(),
        updated_at: "".into(),
    };
    let regex_caps = HashMap::new();
    let form_map = form_values.unwrap_or_default();
    let ctx = ResolveContext {
        app: &app_ctx,
        clipboard_history: &clip,
        regex_captures: &regex_caps,
        form_values: &form_map,
        trigger_lookup: &lookup,
        settings: &settings,
        dry_run: true,
    };
    resolve_preview(&dummy_snippet, &ctx)
}

#[tauri::command]
pub fn sandbox_type(
    state: State<'_, AppState>,
    text: String,
    reset: bool,
) -> Result<SandboxResponse, String> {
    Ok(state.engine.sandbox_input(&text, reset))
}

#[tauri::command]
pub fn open_quick_palette(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let origin = crate::platform::current_foreground_context();
    state.engine.open_palette(&app, origin);
    Ok(())
}

#[tauri::command]
pub fn palette_insert_snippet(
    app: AppHandle,
    state: State<'_, AppState>,
    snippet_id: String,
) -> Result<(), String> {
    state.engine.insert_from_palette(&app, &snippet_id)
}

#[tauri::command]
pub fn palette_close(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.engine.close_palette(&app);
    Ok(())
}

#[tauri::command]
pub fn form_submit(
    app: AppHandle,
    state: State<'_, AppState>,
    input: FormSubmitInput,
) -> Result<(), String> {
    state
        .engine
        .submit_form(&app, &input.request_id, input.values)
}

#[tauri::command]
pub fn form_cancel(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
) -> Result<(), String> {
    state.engine.cancel_form(&app, &request_id);
    Ok(())
}

#[tauri::command]
pub fn get_analytics(
    state: State<'_, AppState>,
    days: Option<i64>,
) -> Result<AnalyticsSummary, String> {
    state
        .engine
        .db
        .get_analytics(days.unwrap_or(30))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_suggestions(state: State<'_, AppState>) -> Result<Vec<PhraseSuggestion>, String> {
    state.engine.db.list_suggestions().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn accept_suggestion(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    trigger: String,
    label: Option<String>,
) -> Result<Snippet, String> {
    let created = state
        .engine
        .db
        .accept_suggestion(&id, &trigger, label)
        .map_err(|e| e.to_string())?;
    state.engine.reload_index()?;
    let _ = app.emit("engine:status-changed", state.engine.status());
    Ok(created)
}

#[tauri::command]
pub fn dismiss_suggestion(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    state
        .engine
        .db
        .dismiss_suggestion(&id)
        .map_err(|e| e.to_string())?;
    let _ = app.emit("engine:status-changed", state.engine.status());
    Ok(())
}

#[tauri::command]
pub fn import_espanso_yaml_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    yaml_content: String,
    folder_id: Option<String>,
    dry_run: bool,
) -> Result<ImportReport, String> {
    let (items, report) = import_espanso_yaml(&yaml_content, folder_id)?;
    if !dry_run {
        for item in items {
            state
                .engine
                .db
                .save_snippet(item)
                .map_err(|e| e.to_string())?;
        }
        state.engine.reload_index()?;
        let _ = app.emit("engine:status-changed", state.engine.status());
    }
    Ok(report)
}

#[tauri::command]
pub fn export_verbum_pack_cmd(
    state: State<'_, AppState>,
    folder_id: Option<String>,
) -> Result<String, String> {
    let mut folders = state.engine.db.list_folders().map_err(|e| e.to_string())?;
    let profiles = state
        .engine
        .db
        .list_app_profiles()
        .map_err(|e| e.to_string())?;
    let mut snippets = state.engine.db.list_snippets().map_err(|e| e.to_string())?;

    if let Some(fid) = folder_id.filter(|s| !s.is_empty()) {
        folders.retain(|f| f.id == fid);
        snippets.retain(|s| s.folder_id.as_deref() == Some(fid.as_str()));
    }

    export_verbum_pack(&folders, &profiles, &snippets)
}

#[tauri::command]
pub fn import_verbum_pack_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    yaml_content: String,
) -> Result<ImportReport, String> {
    let pack = parse_verbum_pack(&yaml_content)?;
    for f in pack.folders {
        state
            .engine
            .db
            .save_folder(folder_to_input(f))
            .map_err(|e| e.to_string())?;
    }
    for p in pack.profiles {
        state
            .engine
            .db
            .save_app_profile(profile_to_input(p))
            .map_err(|e| e.to_string())?;
    }
    let mut imported = 0usize;
    for s in pack.snippets {
        state
            .engine
            .db
            .save_snippet(snippet_to_input(s))
            .map_err(|e| e.to_string())?;
        imported += 1;
    }
    state.engine.reload_index()?;
    let _ = app.emit("engine:status-changed", state.engine.status());
    Ok(ImportReport {
        imported,
        skipped: 0,
        warnings: Vec::new(),
    })
}

#[tauri::command]
pub fn open_data_folder(state: State<'_, AppState>) -> Result<String, String> {
    let path_str = state.data_dir.display().to_string();
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(&state.data_dir)
            .spawn();
    }
    Ok(path_str)
}
