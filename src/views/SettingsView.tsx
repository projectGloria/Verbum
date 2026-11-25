import { useEffect, useState } from "react";
import { FolderOpen, Save, Settings as SettingsIcon } from "lucide-react";
import { api } from "../api/tauri";
import type { AppSettings } from "../types";

export function SettingsView() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);
  const [dataPath, setDataPath] = useState<string | null>(null);

  useEffect(() => {
    api.getSettings().then(setSettings);
  }, []);

  if (!settings) {
    return (
      <div className="flex-1 p-6 text-[var(--text-muted)]">
        Loading settings...
      </div>
    );
  }

  const handleSave = async () => {
    try {
      await api.saveSettings(settings);
      setSavedMsg("Settings saved");
      setTimeout(() => setSavedMsg(null), 1800);
    } catch (err) {
      setSavedMsg(String(err));
    }
  };

  const handleOpenData = async () => {
    const p = await api.openDataFolder();
    setDataPath(p);
  };

  return (
    <div className="flex-1 scroll-pane p-6">
      <div className="max-w-2xl space-y-5">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <SettingsIcon className="w-5 h-5 text-indigo-400" />
            <div>
              <h2 className="text-[15px] font-semibold m-0">Settings</h2>
              <p className="text-[11.5px] text-[var(--text-muted)] m-0">
                Hotkeys, Windows integration, injection timing, scripting policy,
                and privacy controls.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            {savedMsg && (
              <span className="text-[11.5px] text-emerald-400">{savedMsg}</span>
            )}
            <button
              type="button"
              onClick={handleSave}
              className="v-btn v-btn-primary"
            >
              <Save className="w-3.5 h-3.5" />
              Save Settings
            </button>
          </div>
        </div>

        {/* Hotkeys & Startup */}
        <section className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-3">
          <div className="text-[12.5px] font-semibold">Hotkeys & Startup</div>

          <div className="grid grid-cols-2 gap-4">
            <div className="space-y-1">
              <label className="text-[11.5px] text-[var(--text-secondary)]">
                Quick-Search Palette Hotkey
              </label>
              <select
                className="v-select"
                value={settings.palette_hotkey}
                onChange={(e) =>
                  setSettings({ ...settings, palette_hotkey: e.target.value })
                }
              >
                <option value="Alt+Space">Alt+Space (Default)</option>
                <option value="Ctrl+Shift+Space">
                  Ctrl+Shift+Space (PowerToys-friendly)
                </option>
              </select>
            </div>

            <div className="space-y-1">
              <label className="text-[11.5px] text-[var(--text-secondary)]">
                Pause/Resume Hotkey
              </label>
              <input
                className="v-input font-mono"
                value={settings.pause_hotkey}
                disabled
              />
            </div>
          </div>

          <div className="flex items-center justify-between pt-1">
            <div>
              <div className="text-[12.5px]">Launch Verbum at Windows login</div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Registers per-user Run entry under HKCU
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.launch_at_login}
              data-checked={settings.launch_at_login}
              onClick={() =>
                setSettings({
                  ...settings,
                  launch_at_login: !settings.launch_at_login,
                })
              }
              className="v-switch"
            >
              <span className="v-switch-thumb" />
            </button>
          </div>

          <div className="flex items-center justify-between pt-1">
            <div>
              <div className="text-[12.5px]">Minimize to tray on close</div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Keep expansion engine active in background when Studio closes
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.minimize_to_tray}
              data-checked={settings.minimize_to_tray}
              onClick={() =>
                setSettings({
                  ...settings,
                  minimize_to_tray: !settings.minimize_to_tray,
                })
              }
              className="v-switch"
            >
              <span className="v-switch-thumb" />
            </button>
          </div>
        </section>

        {/* Injection & Undo */}
        <section className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-3">
          <div className="text-[12.5px] font-semibold">
            Injection & Backspace Undo
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div className="space-y-1">
              <label className="text-[11.5px] text-[var(--text-secondary)]">
                Unicode Threshold (chars)
              </label>
              <input
                type="number"
                min={8}
                max={250}
                className="v-input"
                value={settings.unicode_threshold}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    unicode_threshold: Number(e.target.value) || 40,
                  })
                }
              />
            </div>

            <div className="space-y-1">
              <label className="text-[11.5px] text-[var(--text-secondary)]">
                Paste Settle Delay (ms)
              </label>
              <input
                type="number"
                min={40}
                max={600}
                className="v-input"
                value={settings.paste_settle_ms}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    paste_settle_ms: Number(e.target.value) || 120,
                  })
                }
              />
            </div>

            <div className="space-y-1">
              <label className="text-[11.5px] text-[var(--text-secondary)]">
                Undo Window (secs)
              </label>
              <input
                type="number"
                min={1}
                max={30}
                className="v-input"
                value={settings.undo_window_secs}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    undo_window_secs: Number(e.target.value) || 5,
                  })
                }
              />
            </div>
          </div>

          <div className="flex items-center justify-between pt-1">
            <div>
              <div className="text-[12.5px]">Backspace-to-Undo Expansion</div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Pressing Backspace right after expansion restores your original
                trigger
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.backspace_undo}
              data-checked={settings.backspace_undo}
              onClick={() =>
                setSettings({
                  ...settings,
                  backspace_undo: !settings.backspace_undo,
                })
              }
              className="v-switch"
            >
              <span className="v-switch-thumb" />
            </button>
          </div>
        </section>

        {/* Scripting & Smart Suggestions */}
        <section className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-3">
          <div className="text-[12.5px] font-semibold">
            Scripting Permissions & Smart Suggestions
          </div>

          <div className="flex items-center justify-between">
            <div>
              <div className="text-[12.5px]">Allow Shell Commands</div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Required globally in addition to each snippet's Shell flag
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.allow_shell}
              data-checked={settings.allow_shell}
              onClick={() =>
                setSettings({ ...settings, allow_shell: !settings.allow_shell })
              }
              className="v-switch"
            >
              <span className="v-switch-thumb" />
            </button>
          </div>

          <div className="flex items-center justify-between">
            <div>
              <div className="text-[12.5px]">Allow HTTP Requests</div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Required globally in addition to each snippet's HTTP flag
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.allow_http}
              data-checked={settings.allow_http}
              onClick={() =>
                setSettings({ ...settings, allow_http: !settings.allow_http })
              }
              className="v-switch"
            >
              <span className="v-switch-thumb" />
            </button>
          </div>

          <div className="flex items-center justify-between pt-1 border-t border-[var(--border-subtle)]">
            <div>
              <div className="text-[12.5px]">
                Smart Suggestions (Privacy-Filtered)
              </div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Detects repeated phrases in memory; paused in password managers
              </div>
            </div>
            <div className="flex items-center gap-3">
              <input
                type="number"
                min={2}
                max={20}
                className="v-input !w-16 !h-7 text-center"
                value={settings.suggestion_threshold}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    suggestion_threshold: Number(e.target.value) || 4,
                  })
                }
                title="Repetition threshold"
              />
              <button
                type="button"
                role="switch"
                aria-checked={settings.smart_suggestions_enabled}
                data-checked={settings.smart_suggestions_enabled}
                onClick={() =>
                  setSettings({
                    ...settings,
                    smart_suggestions_enabled:
                      !settings.smart_suggestions_enabled,
                  })
                }
                className="v-switch"
              >
                <span className="v-switch-thumb" />
              </button>
            </div>
          </div>
        </section>

        {/* Data Directory */}
        <section className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] flex items-center justify-between">
          <div>
            <div className="text-[12.5px] font-medium">
              SQLite Database & Local Data
            </div>
            <div className="text-[11px] text-[var(--text-muted)] font-mono">
              {dataPath ?? "%APPDATA%\\Verbum\\verbum.db"}
            </div>
          </div>
          <button type="button" onClick={handleOpenData} className="v-btn">
            <FolderOpen className="w-3.5 h-3.5" />
            Open Data Folder
          </button>
        </section>
      </div>
    </div>
  );
}
