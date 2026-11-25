pub mod commands;
pub mod db;
pub mod engine;
pub mod interop;
pub mod models;
pub mod platform;

use crate::commands::AppState;
use crate::db::Database;
use crate::engine::worker::EngineHandle;
use directories::BaseDirs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};

fn resolve_data_dir() -> PathBuf {
    if let Some(base) = BaseDirs::new() {
        return base.data_dir().join("Verbum");
    }
    PathBuf::from(".").join("verbum-data")
}

#[cfg(windows)]
fn acquire_single_instance() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    let name: Vec<u16> = "Global\\projectGloria.Verbum.SingleInstance\0"
        .encode_utf16()
        .collect();
    unsafe {
        let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr()));
        if handle.is_ok() && GetLastError() == ERROR_ALREADY_EXISTS {
            let title: Vec<u16> = "Verbum\0".encode_utf16().collect();
            if let Ok(hwnd) = FindWindowW(None, PCWSTR(title.as_ptr())) {
                if !hwnd.0.is_null() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            return false;
        }
        // Keep handle leaked for process lifetime so mutex stays held
        std::mem::forget(handle);
    }
    true
}

#[cfg(not(windows))]
fn acquire_single_instance() -> bool {
    true
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    if !acquire_single_instance() {
        return;
    }

    let data_dir = resolve_data_dir();
    let db_path = data_dir.join("verbum.db");
    let db = Database::open(&db_path).expect("failed to initialize Verbum SQLite database");
    let engine = EngineHandle::new(db).expect("failed to initialize Verbum engine");

    let engine_for_setup = engine.clone();
    let engine_for_events = engine.clone();

    tauri::Builder::default()
        .manage(AppState {
            engine,
            data_dir,
        })
        .setup(move |app| {
            let app_handle = app.handle().clone();
            if let Err(err) = engine_for_setup.start(app_handle.clone()) {
                tracing::error!("Engine start failed: {err}");
            }

            let open_item = MenuItem::with_id(app, "open_studio", "Open Verbum Studio", true, None::<&str>)?;
            let palette_item = MenuItem::with_id(app, "quick_search", "Quick Search (Alt+Space)", true, None::<&str>)?;
            let pause_item = MenuItem::with_id(app, "toggle_pause", "Pause / Resume Expansion", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Verbum", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &palette_item, &pause_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Verbum — Text Expander (Active)");
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let engine_tray = engine_for_setup.clone();
            tray_builder
                .on_menu_event(move |app_h, event| match event.id.as_ref() {
                    "open_studio" => {
                        if let Some(w) = app_h.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                    "quick_search" => {
                        let origin = crate::platform::current_foreground_context();
                        engine_tray.open_palette(app_h, origin);
                    }
                    "toggle_pause" => {
                        let next = !engine_tray.paused.load(Ordering::Relaxed);
                        engine_tray.paused.store(next, Ordering::Release);
                        let _ = app_h.emit("engine:status-changed", engine_tray.status());
                    }
                    "quit" => {
                        app_h.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app_h = tray.app_handle();
                        if let Some(w) = app_h.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let label = window.label();
                if label == "main" {
                    let minimize = engine_for_events
                        .settings
                        .read()
                        .map(|s| s.minimize_to_tray)
                        .unwrap_or(true);
                    if minimize {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                } else if label == "palette" || label == "form" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_folders,
            commands::save_folder,
            commands::delete_folder,
            commands::list_snippets,
            commands::get_snippet,
            commands::save_snippet,
            commands::delete_snippet,
            commands::toggle_snippet,
            commands::search_snippets,
            commands::get_snippet_versions,
            commands::restore_snippet_version,
            commands::get_conflicts,
            commands::list_app_profiles,
            commands::save_app_profile,
            commands::delete_app_profile,
            commands::get_settings,
            commands::save_settings,
            commands::get_engine_status,
            commands::set_engine_paused,
            commands::preview_snippet,
            commands::sandbox_type,
            commands::open_quick_palette,
            commands::palette_insert_snippet,
            commands::palette_close,
            commands::form_submit,
            commands::form_cancel,
            commands::get_analytics,
            commands::list_suggestions,
            commands::accept_suggestion,
            commands::dismiss_suggestion,
            commands::import_espanso_yaml_cmd,
            commands::export_verbum_pack_cmd,
            commands::import_verbum_pack_cmd,
            commands::open_data_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Verbum");
}
