use crate::db::Database;
use crate::engine::matcher::{
    apply_case_propagation, is_word_delimiter, MatchHit, RollingBuffer, SnippetIndex,
};
use crate::engine::resolver::{extract_form_fields, resolve_snippet, ResolveContext};
use crate::engine::suggester::SmartSuggester;
use crate::engine::undo::UndoTracker;
use crate::models::{
    AppSettings, EngineStatus, FormRequestPayload, PasteChord, SandboxResponse,
};
use crate::platform::{
    active_monitor_work_area, current_foreground_context, get_clipboard_text, inject_expansion,
    restore_foreground_window, ActiveAppContext, HookMessage, InjectionPayload,
};
use crossbeam_channel::{unbounded, Sender};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use uuid::Uuid;

#[cfg(windows)]
use crate::platform::windows::hook::WindowsHookGuard;

#[derive(Debug, Clone)]
struct PendingForm {
    hit: MatchHit,
    origin_app: ActiveAppContext,
    already_deleted: bool,
}

#[derive(Clone)]
pub struct EngineHandle {
    pub db: Database,
    pub index: Arc<RwLock<SnippetIndex>>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub paused: Arc<AtomicBool>,
    pub hook_active: Arc<AtomicBool>,
    pub clipboard_ring: Arc<Mutex<VecDeque<String>>>,
    pub origin_hwnd: Arc<Mutex<isize>>,
    pub origin_app: Arc<Mutex<ActiveAppContext>>,
    pub last_expansion_trigger: Arc<Mutex<Option<String>>>,
    pub last_app_exe: Arc<Mutex<Option<String>>>,
    pending_forms: Arc<Mutex<HashMap<String, PendingForm>>>,
    sandbox_buffer: Arc<Mutex<RollingBuffer>>,
    #[cfg(windows)]
    hook_guard: Arc<Mutex<Option<WindowsHookGuard>>>,
}

impl EngineHandle {
    pub fn new(db: Database) -> Result<Self, String> {
        let snippets = db.list_snippets().map_err(|e| e.to_string())?;
        let profiles = db.list_app_profiles().map_err(|e| e.to_string())?;
        let settings = db.get_settings().map_err(|e| e.to_string())?;
        let index = SnippetIndex::compile(&snippets, &profiles);

        let mut ring = VecDeque::with_capacity(10);
        if let Some(clip) = get_clipboard_text() {
            if !clip.is_empty() {
                ring.push_front(clip);
            }
        }

        Ok(Self {
            db,
            index: Arc::new(RwLock::new(index)),
            settings: Arc::new(RwLock::new(settings)),
            paused: Arc::new(AtomicBool::new(false)),
            hook_active: Arc::new(AtomicBool::new(false)),
            clipboard_ring: Arc::new(Mutex::new(ring)),
            origin_hwnd: Arc::new(Mutex::new(0)),
            origin_app: Arc::new(Mutex::new(ActiveAppContext::default())),
            last_expansion_trigger: Arc::new(Mutex::new(None)),
            last_app_exe: Arc::new(Mutex::new(None)),
            pending_forms: Arc::new(Mutex::new(HashMap::new())),
            sandbox_buffer: Arc::new(Mutex::new(RollingBuffer::new(128))),
            #[cfg(windows)]
            hook_guard: Arc::new(Mutex::new(None)),
        })
    }

    pub fn start(&self, app_handle: AppHandle) -> Result<(), String> {
        let (tx, rx): (Sender<HookMessage>, _) = unbounded();

        #[cfg(windows)]
        {
            let alt_space = self
                .settings
                .read()
                .map(|s| s.palette_hotkey.eq_ignore_ascii_case("Alt+Space"))
                .unwrap_or(true);
            match WindowsHookGuard::start(tx.clone(), alt_space) {
                Ok(guard) => {
                    *self.hook_guard.lock().expect("hook guard lock") = Some(guard);
                    self.hook_active.store(true, Ordering::Release);
                }
                Err(err) => {
                    tracing::error!("Failed to start Windows input hook: {err}");
                }
            }
        }

        // Background clipboard watcher (keeps rolling ring fresh without touching clipboard on every key)
        let ring_clone = Arc::clone(&self.clipboard_ring);
        thread::Builder::new()
            .name("verbum-clipboard-ring".into())
            .spawn(move || loop {
                thread::sleep(std::time::Duration::from_millis(900));
                if let Some(text) = get_clipboard_text() {
                    if !text.is_empty() && text.len() < 128 * 1024 {
                        let mut ring = ring_clone.lock().expect("clip ring");
                        if ring.front().map(|s| s.as_str()) != Some(text.as_str()) {
                            ring.push_front(text);
                            while ring.len() > 10 {
                                ring.pop_back();
                            }
                        }
                    }
                }
            })
            .ok();

        let engine = self.clone();
        thread::Builder::new()
            .name("verbum-engine-worker".into())
            .spawn(move || {
                let mut buffer = RollingBuffer::new(128);
                let mut undo = UndoTracker::default();
                let mut suggester = SmartSuggester::default();
                let mut active_app = current_foreground_context();

                while let Ok(msg) = rx.recv() {
                    match msg {
                        HookMessage::FocusChanged(ctx) => {
                            active_app = ctx;
                            buffer.clear();
                            undo.clear();
                            suggester.reset_buffer();
                        }
                        HookMessage::BoundaryReset => {
                            buffer.clear();
                            undo.clear();
                            suggester.reset_buffer();
                        }
                        HookMessage::HotkeyPause => {
                            let next = !engine.paused.load(Ordering::Relaxed);
                            engine.paused.store(next, Ordering::Release);
                            let _ = app_handle.emit("engine:status-changed", engine.status());
                        }
                        HookMessage::HotkeyPalette(ctx) => {
                            engine.open_palette(&app_handle, ctx);
                        }
                        HookMessage::ClipboardTextChanged(txt) => {
                            engine.push_clipboard_text(txt);
                        }
                        HookMessage::Backspace => {
                            if engine.paused.load(Ordering::Relaxed) {
                                continue;
                            }
                            let settings = engine.settings.read().expect("settings").clone();
                            if settings.backspace_undo {
                                if let Some(u) =
                                    undo.take_if_valid(active_app.hwnd, settings.undo_window_secs)
                                {
                                    // Subtract 1 because Windows already delivered the physical Backspace
                                    let delete_remaining = u.expanded_chars.saturating_sub(1);
                                    let payload = InjectionPayload {
                                        delete_chars: delete_remaining,
                                        plain_text: u.trigger_text.clone(),
                                        html_fragment: None,
                                        image_path: None,
                                        body_type: crate::models::BodyType::Plain,
                                        cursor_rewind: 0,
                                    };
                                    let _ = inject_expansion(
                                        &payload,
                                        PasteChord::Unicode,
                                        settings.unicode_threshold.max(200),
                                        settings.paste_settle_ms,
                                    );
                                    buffer.clear();
                                    buffer.push_str(&u.trigger_text);
                                    continue;
                                }
                            }
                            buffer.pop_char();
                            suggester.pop_char();
                        }
                        HookMessage::KeyText(text) => {
                            if engine.paused.load(Ordering::Relaxed) {
                                continue;
                            }
                            undo.clear();
                            let settings = engine.settings.read().expect("settings").clone();

                            if let Some((phrase, count)) = suggester.push_text(
                                &text,
                                &active_app,
                                settings.smart_suggestions_enabled,
                                settings.suggestion_threshold,
                            ) {
                                let _ = engine.db.upsert_phrase_suggestion(&phrase, count);
                            }

                            let mut expanded = false;
                            for ch in text.chars() {
                                if is_word_delimiter(ch) {
                                    let delim = ch.to_string();
                                    let hit = {
                                        let idx = engine.index.read().expect("index");
                                        idx.match_word(buffer.as_str(), &delim, &active_app)
                                    };
                                    if let Some(hit) = hit {
                                        engine.execute_match_hit(
                                            &app_handle,
                                            hit,
                                            &active_app,
                                            &mut undo,
                                            true,
                                        );
                                        buffer.clear();
                                        expanded = true;
                                        break;
                                    }
                                }

                                let mut one = [0u8; 4];
                                let s = ch.encode_utf8(&mut one);
                                buffer.push_str(s);

                                let hit = {
                                    let idx = engine.index.read().expect("index");
                                    idx.match_instant(buffer.as_str(), &active_app)
                                };
                                if let Some(hit) = hit {
                                    engine.execute_match_hit(
                                        &app_handle,
                                        hit,
                                        &active_app,
                                        &mut undo,
                                        true,
                                    );
                                    buffer.clear();
                                    expanded = true;
                                    break;
                                }
                            }
                            let _ = expanded;
                        }
                    }
                }
            })
            .map_err(|e| format!("Failed to spawn worker thread: {e}"))?;

        Ok(())
    }

    pub fn reload_index(&self) -> Result<(), String> {
        let snippets = self.db.list_snippets().map_err(|e| e.to_string())?;
        let profiles = self.db.list_app_profiles().map_err(|e| e.to_string())?;
        let compiled = SnippetIndex::compile(&snippets, &profiles);
        *self.index.write().expect("index write") = compiled;
        Ok(())
    }

    pub fn reload_settings(&self) -> Result<(), String> {
        let settings = self.db.get_settings().map_err(|e| e.to_string())?;
        #[cfg(windows)]
        {
            let alt_space = settings.palette_hotkey.eq_ignore_ascii_case("Alt+Space");
            if let Some(guard) = self.hook_guard.lock().expect("hook lock").as_ref() {
                guard.set_alt_space_enabled(alt_space);
            }
        }
        *self.settings.write().expect("settings write") = settings;
        Ok(())
    }

    pub fn status(&self) -> EngineStatus {
        let snippets = self.db.list_snippets().unwrap_or_default();
        let profiles = self.db.list_app_profiles().unwrap_or_default();
        let conflicts = crate::engine::conflicts::analyze_conflicts(&snippets, &profiles);
        let pending_suggestions = self.db.list_suggestions().map(|v| v.len()).unwrap_or(0);
        let active_triggers = self
            .index
            .read()
            .map(|i| i.active_trigger_count())
            .unwrap_or(0);

        EngineStatus {
            paused: self.paused.load(Ordering::Relaxed),
            hook_active: self.hook_active.load(Ordering::Relaxed),
            active_triggers,
            total_snippets: snippets.len(),
            conflicts_count: conflicts.len(),
            pending_suggestions,
            last_expansion_trigger: self.last_expansion_trigger.lock().unwrap().clone(),
            last_app_exe: self.last_app_exe.lock().unwrap().clone(),
        }
    }

    pub fn push_clipboard_text(&self, text: String) {
        if text.is_empty() {
            return;
        }
        let mut ring = self.clipboard_ring.lock().expect("clip ring");
        if ring.front().map(|s| s.as_str()) != Some(text.as_str()) {
            ring.push_front(text);
            while ring.len() > 10 {
                ring.pop_back();
            }
        }
    }

    pub fn clipboard_snapshot_vec(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .clipboard_ring
            .lock()
            .expect("clip ring")
            .iter()
            .cloned()
            .collect();
        if v.is_empty() {
            if let Some(now) = get_clipboard_text() {
                v.push(now);
            }
        }
        v
    }

    pub fn open_palette(&self, app_handle: &AppHandle, origin: ActiveAppContext) {
        *self.origin_hwnd.lock().unwrap() = origin.hwnd;
        *self.origin_app.lock().unwrap() = origin.clone();

        if let Some(win) = app_handle.get_webview_window("palette") {
            let rect = active_monitor_work_area(origin.hwnd);
            let x = rect.x + (rect.width - 640) / 2;
            let y = rect.y + (rect.height / 5).max(48);
            let _ = win.set_position(PhysicalPosition::new(x, y));
            let _ = win.show();
            let _ = win.set_focus();
            let _ = win.emit("palette:opened", origin);
        }
    }

    fn execute_match_hit(
        &self,
        app_handle: &AppHandle,
        hit: MatchHit,
        active_app: &ActiveAppContext,
        undo: &mut UndoTracker,
        has_typed_trigger: bool,
    ) {
        let fields = extract_form_fields(&hit.snippet.body);
        if !fields.is_empty() {
            let req_id = Uuid::new_v4().to_string();
            let payload = FormRequestPayload {
                request_id: req_id.clone(),
                snippet_id: hit.snippet.id.clone(),
                snippet_label: hit.snippet.label.clone(),
                trigger_used: hit.trigger_typed.clone(),
                body_template: hit.snippet.body.clone(),
                body_type: hit.snippet.body_type,
                fields,
            };
            self.pending_forms.lock().unwrap().insert(
                req_id,
                PendingForm {
                    hit,
                    origin_app: active_app.clone(),
                    already_deleted: false,
                },
            );
            if let Some(win) = app_handle.get_webview_window("form") {
                let rect = active_monitor_work_area(active_app.hwnd);
                let x = rect.x + (rect.width - 520) / 2;
                let y = rect.y + (rect.height - 460) / 3;
                let _ = win.set_position(PhysicalPosition::new(x, y));
                let _ = win.show();
                let _ = win.set_focus();
                let _ = app_handle.emit("form:open", payload);
            }
            return;
        }

        self.perform_direct_injection(
            app_handle,
            &hit,
            active_app,
            &HashMap::new(),
            Some(undo),
            has_typed_trigger,
        );
    }

    fn perform_direct_injection(
        &self,
        app_handle: &AppHandle,
        hit: &MatchHit,
        active_app: &ActiveAppContext,
        form_values: &HashMap<String, String>,
        undo: Option<&mut UndoTracker>,
        has_typed_trigger: bool,
    ) {
        let settings = self.settings.read().expect("settings").clone();
        let clip_vec = self.clipboard_snapshot_vec();
        let lookup = self.index.read().expect("index").trigger_lookup.clone();

        let ctx = ResolveContext {
            app: active_app,
            clipboard_history: &clip_vec,
            regex_captures: &hit.regex_captures,
            form_values,
            trigger_lookup: &lookup,
            settings: &settings,
            dry_run: false,
        };

        let Ok(mut resolved) = resolve_snippet(&hit.snippet, &ctx) else {
            return;
        };

        if hit.snippet.propagate_case {
            resolved.plain_text = apply_case_propagation(&hit.trigger_typed, &resolved.plain_text);
            if let Some(html) = resolved.html_fragment.take() {
                resolved.html_fragment = Some(apply_case_propagation(&hit.trigger_typed, &html));
            }
        }

        if let Some(delim) = &hit.trailing_delimiter {
            resolved.plain_text.push_str(delim);
            if resolved.cursor_rewind > 0 {
                resolved.cursor_rewind += delim.chars().count();
            }
        }

        let delete_chars = if has_typed_trigger { hit.delete_chars } else { 0 };
        let expanded_chars = resolved.plain_text.chars().count();

        let payload = InjectionPayload {
            delete_chars,
            plain_text: resolved.plain_text,
            html_fragment: resolved.html_fragment,
            image_path: resolved.image_path,
            body_type: hit.snippet.body_type,
            cursor_rewind: resolved.cursor_rewind,
        };

        if inject_expansion(
            &payload,
            hit.paste_chord,
            settings.unicode_threshold,
            settings.paste_settle_ms,
        )
        .is_ok()
        {
            if let Some(u) = undo {
                let mut original = hit.trigger_typed.clone();
                if let Some(d) = &hit.trailing_delimiter {
                    original.push_str(d);
                }
                u.record(active_app.hwnd, original, expanded_chars, payload.cursor_rewind);
            }
            let saved = (expanded_chars as i64) - (hit.trigger_typed.chars().count() as i64);
            let _ = self.db.record_expansion(
                &hit.snippet.id,
                &hit.trigger_typed,
                &active_app.exe_name,
                saved.max(0),
            );
            *self.last_expansion_trigger.lock().unwrap() = Some(hit.trigger_typed.clone());
            *self.last_app_exe.lock().unwrap() = Some(active_app.exe_name.clone());
            let _ = app_handle.emit("engine:expanded", &hit.snippet.id);
        }
    }

    pub fn insert_from_palette(&self, app_handle: &AppHandle, snippet_id: &str) -> Result<(), String> {
        let snippet = self.db.get_snippet(snippet_id).map_err(|e| e.to_string())?;
        let origin = self.origin_app.lock().unwrap().clone();
        let origin_hwnd = origin.hwnd;

        if let Some(win) = app_handle.get_webview_window("palette") {
            let _ = win.hide();
        }
        restore_foreground_window(origin_hwnd);

        let paste_chord = self
            .index
            .read()
            .expect("index")
            .resolve_paste_chord(&snippet, &origin);
        let trigger_used = snippet
            .triggers
            .first()
            .cloned()
            .unwrap_or_else(|| snippet.label.clone());

        let hit = MatchHit {
            snippet,
            trigger_typed: trigger_used,
            delete_chars: 0,
            trailing_delimiter: None,
            regex_captures: HashMap::new(),
            paste_chord,
        };

        let fields = extract_form_fields(&hit.snippet.body);
        if !fields.is_empty() {
            let req_id = Uuid::new_v4().to_string();
            let payload = FormRequestPayload {
                request_id: req_id.clone(),
                snippet_id: hit.snippet.id.clone(),
                snippet_label: hit.snippet.label.clone(),
                trigger_used: hit.trigger_typed.clone(),
                body_template: hit.snippet.body.clone(),
                body_type: hit.snippet.body_type,
                fields,
            };
            self.pending_forms.lock().unwrap().insert(
                req_id,
                PendingForm {
                    hit,
                    origin_app: origin.clone(),
                    already_deleted: true,
                },
            );
            if let Some(win) = app_handle.get_webview_window("form") {
                let rect = active_monitor_work_area(origin.hwnd);
                let x = rect.x + (rect.width - 520) / 2;
                let y = rect.y + (rect.height - 460) / 3;
                let _ = win.set_position(PhysicalPosition::new(x, y));
                let _ = win.show();
                let _ = win.set_focus();
                let _ = app_handle.emit("form:open", payload);
            }
            return Ok(());
        }

        self.perform_direct_injection(app_handle, &hit, &origin, &HashMap::new(), None, false);
        Ok(())
    }

    pub fn close_palette(&self, app_handle: &AppHandle) {
        let origin_hwnd = *self.origin_hwnd.lock().unwrap();
        if let Some(win) = app_handle.get_webview_window("palette") {
            let _ = win.hide();
        }
        restore_foreground_window(origin_hwnd);
    }

    pub fn submit_form(
        &self,
        app_handle: &AppHandle,
        request_id: &str,
        values: HashMap<String, String>,
    ) -> Result<(), String> {
        let pending = self
            .pending_forms
            .lock()
            .unwrap()
            .remove(request_id)
            .ok_or_else(|| "Form request expired or unknown".to_string())?;

        if let Some(win) = app_handle.get_webview_window("form") {
            let _ = win.hide();
        }
        restore_foreground_window(pending.origin_app.hwnd);

        self.perform_direct_injection(
            app_handle,
            &pending.hit,
            &pending.origin_app,
            &values,
            None,
            !pending.already_deleted,
        );
        Ok(())
    }

    pub fn cancel_form(&self, app_handle: &AppHandle, request_id: &str) {
        let pending = self.pending_forms.lock().unwrap().remove(request_id);
        if let Some(win) = app_handle.get_webview_window("form") {
            let _ = win.hide();
        }
        if let Some(p) = pending {
            restore_foreground_window(p.origin_app.hwnd);
        }
    }

    pub fn sandbox_input(&self, text: &str, reset: bool) -> SandboxResponse {
        let mut buf = self.sandbox_buffer.lock().expect("sandbox buf");
        if reset {
            buf.clear();
        }
        let app = ActiveAppContext {
            hwnd: 0,
            exe_name: "verbum-sandbox.exe".into(),
            window_title: "Verbum Test Sandbox".into(),
            class_name: "".into(),
        };

        let mut hit_opt: Option<MatchHit> = None;
        let idx = self.index.read().expect("index");
        for ch in text.chars() {
            if is_word_delimiter(ch) {
                let delim = ch.to_string();
                if let Some(hit) = idx.match_word(buf.as_str(), &delim, &app) {
                    hit_opt = Some(hit);
                    buf.clear();
                    break;
                }
            }
            let mut one = [0u8; 4];
            let s = ch.encode_utf8(&mut one);
            buf.push_str(s);
            if let Some(hit) = idx.match_instant(buf.as_str(), &app) {
                hit_opt = Some(hit);
                buf.clear();
                break;
            }
        }

        let Some(hit) = hit_opt else {
            return SandboxResponse {
                matched: false,
                trigger_used: None,
                snippet_label: None,
                output_text: String::new(),
                cursor_offset: None,
                form_fields: Vec::new(),
                warnings: Vec::new(),
            };
        };

        let settings = self.settings.read().expect("settings").clone();
        let clip = self.clipboard_snapshot_vec();
        let form_fields = extract_form_fields(&hit.snippet.body);
        let mut defaults = HashMap::new();
        for f in &form_fields {
            defaults.insert(f.name.clone(), f.default_value.clone());
        }
        let ctx = ResolveContext {
            app: &app,
            clipboard_history: &clip,
            regex_captures: &hit.regex_captures,
            form_values: &defaults,
            trigger_lookup: &idx.trigger_lookup,
            settings: &settings,
            dry_run: true,
        };

        match resolve_snippet(&hit.snippet, &ctx) {
            Ok(mut out) => {
                if hit.snippet.propagate_case {
                    out.plain_text = apply_case_propagation(&hit.trigger_typed, &out.plain_text);
                }
                if let Some(d) = &hit.trailing_delimiter {
                    out.plain_text.push_str(d);
                }
                SandboxResponse {
                    matched: true,
                    trigger_used: Some(hit.trigger_typed),
                    snippet_label: Some(hit.snippet.label),
                    output_text: out.plain_text,
                    cursor_offset: out.cursor_offset,
                    form_fields,
                    warnings: out.warnings,
                }
            }
            Err(err) => SandboxResponse {
                matched: true,
                trigger_used: Some(hit.trigger_typed),
                snippet_label: Some(hit.snippet.label),
                output_text: format!("[error: {err}]"),
                cursor_offset: None,
                form_fields,
                warnings: vec![err],
            },
        }
    }
}
