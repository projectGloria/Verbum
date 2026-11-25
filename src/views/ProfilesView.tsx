import { useEffect, useState } from "react";
import { Plus, Shield, Trash2 } from "lucide-react";
import { api } from "../api/tauri";
import type {
  AppProfile,
  AppProfileInput,
  PasteChord,
  ProfileMode,
} from "../types";

interface ProfilesViewProps {
  profiles: AppProfile[];
  onRefresh: () => Promise<void>;
}

const EMPTY_PROFILE: AppProfileInput = {
  id: null,
  name: "",
  mode: "deny",
  exe_patterns: [],
  title_regex: null,
  paste_chord: "auto",
  enabled: true,
};

export function ProfilesView({ profiles, onRefresh }: ProfilesViewProps) {
  const [selectedId, setSelectedId] = useState<string | null>(
    profiles[0]?.id ?? null
  );
  const [draft, setDraft] = useState<AppProfileInput>(EMPTY_PROFILE);
  const [exeInput, setExeInput] = useState("");
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!selectedId) return;
    const p = profiles.find((x) => x.id === selectedId);
    if (p) {
      setDraft({
        id: p.id,
        name: p.name,
        mode: p.mode,
        exe_patterns: p.exe_patterns,
        title_regex: p.title_regex,
        paste_chord: p.paste_chord,
        enabled: p.enabled,
      });
      setExeInput(p.exe_patterns.join(", "));
    }
  }, [selectedId, profiles]);

  const handleNew = () => {
    setSelectedId(null);
    setDraft(EMPTY_PROFILE);
    setExeInput("");
  };

  const handleSave = async () => {
    if (!draft.name.trim()) {
      setStatusMsg("Profile name is required");
      return;
    }
    const exe_patterns = exeInput
      .split(/[\n,]+/)
      .map((s) => s.trim().toLowerCase())
      .filter(Boolean);
    const saved = await api.saveAppProfile({
      ...draft,
      exe_patterns,
      title_regex: draft.title_regex?.trim() ? draft.title_regex.trim() : null,
    });
    setSelectedId(saved.id);
    await onRefresh();
    setStatusMsg("Saved");
    setTimeout(() => setStatusMsg(null), 1600);
  };

  const handleDelete = async () => {
    if (!draft.id) return;
    await api.deleteAppProfile(draft.id);
    setSelectedId(null);
    setDraft(EMPTY_PROFILE);
    setExeInput("");
    await onRefresh();
  };

  return (
    <div className="flex-1 min-h-0 flex overflow-hidden">
      <aside className="w-72 shrink-0 border-r border-[var(--border-subtle)] bg-[var(--bg-panel)] flex flex-col min-h-0">
        <div className="p-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
          <span className="text-[12.5px] font-semibold">App Profiles</span>
          <button
            type="button"
            onClick={handleNew}
            className="v-btn v-btn-primary !h-7 !px-2 text-[11.5px]"
          >
            <Plus className="w-3.5 h-3.5" /> New
          </button>
        </div>

        <div className="flex-1 scroll-pane p-2 space-y-1.5">
          {profiles.map((p) => (
            <div
              key={p.id}
              onClick={() => setSelectedId(p.id)}
              className={`p-2.5 rounded-lg border transition-colors duration-150 cursor-pointer ${
                selectedId === p.id
                  ? "bg-[var(--bg-elevated)] border-[var(--accent)]/60"
                  : "bg-[#0f1118] border-[var(--border-subtle)] hover:border-[var(--border-strong)]"
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-[12.5px] font-medium truncate">
                  {p.name}
                </span>
                <span
                  className={`text-[10px] uppercase px-1.5 py-0.5 rounded font-semibold ${
                    p.mode === "deny"
                      ? "bg-rose-500/15 text-rose-300"
                      : "bg-emerald-500/15 text-emerald-300"
                  }`}
                >
                  {p.mode}
                </span>
              </div>
              <div className="text-[11px] text-[var(--text-muted)] mt-1 truncate">
                {p.exe_patterns.join(", ") || "Any executable"}
              </div>
            </div>
          ))}
        </div>
      </aside>

      <main className="flex-1 scroll-pane p-6">
        <div className="max-w-2xl space-y-5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2.5">
              <Shield className="w-5 h-5 text-indigo-400" />
              <div>
                <h2 className="text-[15px] font-semibold m-0">
                  {draft.id ? "Edit App Profile" : "New App Profile"}
                </h2>
                <p className="text-[11.5px] text-[var(--text-muted)] m-0">
                  Control where expansions run and customize paste shortcuts per
                  application.
                </p>
              </div>
            </div>

            <div className="flex items-center gap-2">
              {statusMsg && (
                <span className="text-[11.5px] text-emerald-400">
                  {statusMsg}
                </span>
              )}
              {draft.id && (
                <button
                  type="button"
                  onClick={handleDelete}
                  className="v-btn v-btn-danger"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              )}
              <button
                type="button"
                onClick={handleSave}
                className="v-btn v-btn-primary"
              >
                Save Profile
              </button>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-4">
            <div className="space-y-1.5">
              <label className="text-[11.5px] font-medium text-[var(--text-secondary)]">
                Profile Name
              </label>
              <input
                className="v-input"
                placeholder="e.g. Terminals or Password Managers"
                value={draft.name}
                onChange={(e) =>
                  setDraft((p) => ({ ...p, name: e.target.value }))
                }
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-[11.5px] font-medium text-[var(--text-secondary)]">
                Rule Mode
              </label>
              <select
                className="v-select"
                value={draft.mode}
                onChange={(e) =>
                  setDraft((p) => ({
                    ...p,
                    mode: e.target.value as ProfileMode,
                  }))
                }
              >
                <option value="deny">Deny (Block expansion globally)</option>
                <option value="allow">Allow / Override Paste Chord</option>
              </select>
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="text-[11.5px] font-medium text-[var(--text-secondary)]">
              Executable Names (comma-separated, e.g. code.exe,
              windowsterminal.exe)
            </label>
            <textarea
              rows={3}
              className="v-textarea font-mono text-[12px]"
              value={exeInput}
              onChange={(e) => setExeInput(e.target.value)}
              placeholder="notepad.exe, code.exe"
            />
          </div>

          <div className="grid grid-cols-2 gap-4">
            <div className="space-y-1.5">
              <label className="text-[11.5px] font-medium text-[var(--text-secondary)]">
                Optional Window Title Regex
              </label>
              <input
                className="v-input font-mono"
                placeholder="e.g. .*Private.*"
                value={draft.title_regex ?? ""}
                onChange={(e) =>
                  setDraft((p) => ({ ...p, title_regex: e.target.value }))
                }
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-[11.5px] font-medium text-[var(--text-secondary)]">
                Paste Chord
              </label>
              <select
                className="v-select"
                value={draft.paste_chord}
                onChange={(e) =>
                  setDraft((p) => ({
                    ...p,
                    paste_chord: e.target.value as PasteChord,
                  }))
                }
              >
                <option value="auto">Auto (Unicode short / Ctrl+V long)</option>
                <option value="ctrl_v">Ctrl+V</option>
                <option value="shift_insert">Shift+Insert (Terminals)</option>
                <option value="ctrl_shift_v">Ctrl+Shift+V</option>
                <option value="unicode">Force Direct Unicode</option>
              </select>
            </div>
          </div>

          <label className="flex items-center gap-2.5 text-[12.5px] cursor-pointer">
            <input
              type="checkbox"
              className="v-checkbox"
              checked={draft.enabled}
              onChange={(e) =>
                setDraft((p) => ({ ...p, enabled: e.target.checked }))
              }
            />
            Profile Enabled
          </label>
        </div>
      </main>
    </div>
  );
}
