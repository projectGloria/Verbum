import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Code2,
  Eye,
  FileText,
  FlaskConical,
  FolderPlus,
  History,
  Image as ImageIcon,
  Layers,
  Plus,
  RotateCcw,
  Save,
  Search,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../api/tauri";
import type {
  AppProfile,
  BodyType,
  ConflictIssue,
  Folder,
  PreviewResult,
  SandboxResponse,
  Snippet,
  SnippetInput,
  SnippetVersion,
  TriggerMode,
} from "../types";
import {
  conflictBadgeLabel,
  groupConflictsBySnippet,
  insertTokenAtCursor,
  normalizeTriggerList,
  snippetHasForm,
  snippetUsesScripting,
  VARIABLE_TOKENS,
} from "../utils/templateHelpers";

type SmartFilter =
  | "all"
  | "conflicts"
  | "forms"
  | "rich"
  | "scripts"
  | "disabled";

interface SnippetsViewProps {
  folders: Folder[];
  snippets: Snippet[];
  profiles: AppProfile[];
  conflicts: ConflictIssue[];
  initialFilter?: SmartFilter;
  onRefresh: () => Promise<void>;
}

const EMPTY_DRAFT: SnippetInput = {
  id: null,
  folder_id: null,
  label: "",
  triggers: [],
  trigger_mode: "instant",
  body: "",
  body_type: "plain",
  propagate_case: false,
  enabled: true,
  allow_shell: false,
  allow_http: false,
  app_profile_id: null,
  notes: "",
  tags: [],
};

export function SnippetsView({
  folders,
  snippets,
  profiles,
  conflicts,
  initialFilter = "all",
  onRefresh,
}: SnippetsViewProps) {
  const [selectedFolder, setSelectedFolder] = useState<string | null>(null);
  const [smartFilter, setSmartFilter] = useState<SmartFilter>(initialFilter);
  const [selectedTag, setSelectedTag] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(
    snippets[0]?.id ?? null
  );
  const [draft, setDraft] = useState<SnippetInput>(EMPTY_DRAFT);
  const [triggerInput, setTriggerInput] = useState("");
  const [tagInput, setTagInput] = useState("");
  const [saving, setSaving] = useState(false);
  const [saveFeedback, setSaveFeedback] = useState<string | null>(null);
  const [preview, setPreview] = useState<PreviewResult | null>(null);
  const [showVersions, setShowVersions] = useState(false);
  const [versions, setVersions] = useState<SnippetVersion[]>([]);
  const [showSandbox, setShowSandbox] = useState(true);
  const [sandboxText, setSandboxText] = useState("");
  const [sandboxResult, setSandboxResult] = useState<SandboxResponse | null>(
    null
  );
  const [newFolderName, setNewFolderName] = useState("");
  const [creatingFolder, setCreatingFolder] = useState(false);

  const bodyRef = useRef<HTMLTextAreaElement | null>(null);

  useEffect(() => {
    setSmartFilter(initialFilter);
  }, [initialFilter]);

  const conflictMap = useMemo(
    () => groupConflictsBySnippet(conflicts),
    [conflicts]
  );

  const allTags = useMemo(() => {
    const set = new Set<string>();
    for (const s of snippets) {
      for (const t of s.tags) set.add(t);
    }
    return Array.from(set).sort();
  }, [snippets]);

  const filteredSnippets = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return snippets.filter((s) => {
      if (selectedFolder && s.folder_id !== selectedFolder) return false;
      if (selectedTag && !s.tags.includes(selectedTag)) return false;
      if (smartFilter === "conflicts" && !(conflictMap[s.id]?.length > 0))
        return false;
      if (smartFilter === "forms" && !snippetHasForm(s)) return false;
      if (smartFilter === "rich" && s.body_type === "plain") return false;
      if (smartFilter === "scripts" && !snippetUsesScripting(s)) return false;
      if (smartFilter === "disabled" && s.enabled) return false;

      if (!q) return true;
      return (
        s.label.toLowerCase().includes(q) ||
        s.triggers.some((t) => t.toLowerCase().includes(q)) ||
        s.body.toLowerCase().includes(q) ||
        s.tags.some((t) => t.toLowerCase().includes(q))
      );
    });
  }, [
    snippets,
    selectedFolder,
    selectedTag,
    smartFilter,
    searchQuery,
    conflictMap,
  ]);

  // Sync draft when selection changes
  useEffect(() => {
    if (!selectedId) return;
    const found = snippets.find((s) => s.id === selectedId);
    if (found) {
      setDraft({
        id: found.id,
        folder_id: found.folder_id,
        label: found.label,
        triggers: found.triggers,
        trigger_mode: found.trigger_mode,
        body: found.body,
        body_type: found.body_type,
        propagate_case: found.propagate_case,
        enabled: found.enabled,
        allow_shell: found.allow_shell,
        allow_http: found.allow_http,
        app_profile_id: found.app_profile_id,
        notes: found.notes,
        tags: found.tags,
      });
      setShowVersions(false);
    }
  }, [selectedId, snippets]);

  // Live preview debounce
  useEffect(() => {
    const timer = setTimeout(() => {
      api
        .previewSnippet({
          body: draft.body,
          bodyType: draft.body_type,
          allowShell: draft.allow_shell,
          allowHttp: draft.allow_http,
        })
        .then(setPreview)
        .catch(() => {});
    }, 160);
    return () => clearTimeout(timer);
  }, [draft.body, draft.body_type, draft.allow_shell, draft.allow_http]);

  const handleNewSnippet = () => {
    setSelectedId(null);
    setDraft({
      ...EMPTY_DRAFT,
      folder_id: selectedFolder ?? folders[0]?.id ?? null,
    });
    setTriggerInput("");
    setTagInput("");
    setShowVersions(false);
  };

  const handleAddTrigger = () => {
    if (!triggerInput.trim()) return;
    setDraft((prev) => ({
      ...prev,
      triggers: normalizeTriggerList(prev.triggers, triggerInput),
    }));
    setTriggerInput("");
  };

  const handleRemoveTrigger = (trig: string) => {
    setDraft((prev) => ({
      ...prev,
      triggers: prev.triggers.filter((t) => t !== trig),
    }));
  };

  const handleAddTag = () => {
    const clean = tagInput.trim().toLowerCase();
    if (!clean) return;
    if (!draft.tags.includes(clean)) {
      setDraft((prev) => ({ ...prev, tags: [...prev.tags, clean] }));
    }
    setTagInput("");
  };

  const handleSave = async () => {
    if (!draft.label.trim()) {
      setSaveFeedback("Label is required");
      return;
    }
    setSaving(true);
    try {
      const pendingTriggers = triggerInput.trim()
        ? normalizeTriggerList(draft.triggers, triggerInput)
        : draft.triggers;
      const saved = await api.saveSnippet({
        ...draft,
        triggers: pendingTriggers,
      });
      setTriggerInput("");
      setSelectedId(saved.id);
      await onRefresh();
      setSaveFeedback("Saved");
      setTimeout(() => setSaveFeedback(null), 1800);
    } catch (err) {
      setSaveFeedback(String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async () => {
    if (!draft.id) return;
    await api.deleteSnippet(draft.id);
    setSelectedId(null);
    setDraft(EMPTY_DRAFT);
    await onRefresh();
  };

  const handleInsertVariable = (token: string) => {
    const el = bodyRef.current;
    const start = el?.selectionStart ?? draft.body.length;
    const end = el?.selectionEnd ?? draft.body.length;
    const { nextBody, nextCaret } = insertTokenAtCursor(
      draft.body,
      start,
      end,
      token
    );
    setDraft((prev) => ({ ...prev, body: nextBody }));
    requestAnimationFrame(() => {
      if (el) {
        el.focus();
        el.setSelectionRange(nextCaret, nextCaret);
      }
    });
  };

  const handleOpenVersions = async () => {
    if (!draft.id) return;
    const next = !showVersions;
    setShowVersions(next);
    if (next) {
      const list = await api.getSnippetVersions(draft.id);
      setVersions(list);
    }
  };

  const handleRestoreVersion = async (versionId: string) => {
    const restored = await api.restoreSnippetVersion(versionId);
    setSelectedId(restored.id);
    setShowVersions(false);
    await onRefresh();
  };

  const handleCreateFolder = async () => {
    const name = newFolderName.trim();
    if (!name) return;
    await api.saveFolder({
      id: null,
      name,
      icon: "folder",
      color: "#6366f1",
      parent_id: null,
      sort_order: folders.length + 1,
      app_profile_id: null,
    });
    setNewFolderName("");
    setCreatingFolder(false);
    await onRefresh();
  };

  const handleSandboxChange = async (value: string) => {
    setSandboxText(value);
    if (!value) {
      await api.sandboxType("", true);
      setSandboxResult(null);
      return;
    }
    const res = await api.sandboxType(value, true);
    setSandboxResult(res);
    if (res.matched && res.trigger_used) {
      const idx = value.lastIndexOf(res.trigger_used);
      if (idx !== -1) {
        const prefix = value.slice(0, idx);
        const suffix = value.slice(idx + res.trigger_used.length);
        setSandboxText(prefix + res.output_text + suffix);
      }
    }
  };

  const activeConflicts = draft.id ? conflictMap[draft.id] ?? [] : [];

  return (
    <div className="flex-1 min-h-0 flex overflow-hidden">
      {/* Left Rail: Folders & Smart Filters */}
      <aside className="w-52 shrink-0 border-r border-[var(--border-subtle)] bg-[var(--bg-panel)] flex flex-col min-h-0">
        <div className="p-3 flex-1 scroll-pane space-y-5">
          <div>
            <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5 px-2">
              Views
            </div>
            <div className="space-y-0.5">
              {(
                [
                  ["all", "All Snippets", snippets.length],
                  ["conflicts", "Conflicts", conflicts.length],
                  [
                    "forms",
                    "Interactive Forms",
                    snippets.filter(snippetHasForm).length,
                  ],
                  [
                    "rich",
                    "Rich / Media",
                    snippets.filter((s) => s.body_type !== "plain").length,
                  ],
                  [
                    "scripts",
                    "Scripts & HTTP",
                    snippets.filter(snippetUsesScripting).length,
                  ],
                  [
                    "disabled",
                    "Disabled",
                    snippets.filter((s) => !s.enabled).length,
                  ],
                ] as const
              ).map(([key, label, count]) => {
                const active =
                  smartFilter === key && !selectedFolder && !selectedTag;
                return (
                  <button
                    key={key}
                    type="button"
                    onClick={() => {
                      setSmartFilter(key);
                      setSelectedFolder(null);
                      setSelectedTag(null);
                    }}
                    className={`w-full flex items-center justify-between px-2.5 py-1.5 rounded-md text-[12px] transition-colors duration-150 cursor-pointer ${
                      active
                        ? "bg-[var(--accent-soft)] text-[var(--text-primary)] font-medium"
                        : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                    }`}
                  >
                    <span className="truncate">{label}</span>
                    <span
                      className={`text-[10.5px] px-1.5 rounded-full ${
                        key === "conflicts" && count > 0
                          ? "bg-rose-500/20 text-rose-300"
                          : "text-[var(--text-muted)]"
                      }`}
                    >
                      {count}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          <div>
            <div className="flex items-center justify-between px-2 mb-1.5">
              <span className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                Folders
              </span>
              <button
                type="button"
                onClick={() => setCreatingFolder((v) => !v)}
                title="New Folder"
                className="p-0.5 rounded text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
              >
                <FolderPlus className="w-3.5 h-3.5" />
              </button>
            </div>

            {creatingFolder && (
              <div className="px-1 mb-2 flex gap-1">
                <input
                  className="v-input !py-1 !text-[11.5px]"
                  placeholder="Folder name"
                  value={newFolderName}
                  onChange={(e) => setNewFolderName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleCreateFolder();
                    if (e.key === "Escape") setCreatingFolder(false);
                  }}
                  autoFocus
                />
                <button
                  type="button"
                  onClick={handleCreateFolder}
                  className="v-btn v-btn-primary !h-7 !px-2 text-[11px]"
                >
                  Add
                </button>
              </div>
            )}

            <div className="space-y-0.5">
              {folders.map((folder) => {
                const active = selectedFolder === folder.id;
                const count = snippets.filter(
                  (s) => s.folder_id === folder.id
                ).length;
                return (
                  <button
                    key={folder.id}
                    type="button"
                    onClick={() => {
                      setSelectedFolder(active ? null : folder.id);
                      setSmartFilter("all");
                      setSelectedTag(null);
                    }}
                    className={`w-full flex items-center justify-between px-2.5 py-1.5 rounded-md text-[12px] transition-colors duration-150 cursor-pointer ${
                      active
                        ? "bg-[var(--accent-soft)] text-[var(--text-primary)] font-medium"
                        : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                    }`}
                  >
                    <span className="flex items-center gap-2 truncate">
                      <span
                        className="w-2 h-2 rounded-full shrink-0"
                        style={{ backgroundColor: folder.color }}
                      />
                      <span className="truncate">{folder.name}</span>
                    </span>
                    <span className="text-[10.5px] text-[var(--text-muted)]">
                      {count}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {allTags.length > 0 && (
            <div>
              <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5 px-2">
                Tags
              </div>
              <div className="flex flex-wrap gap-1 px-1.5">
                {allTags.map((tag) => {
                  const active = selectedTag === tag;
                  return (
                    <button
                      key={tag}
                      type="button"
                      onClick={() => setSelectedTag(active ? null : tag)}
                      className={`px-2 py-0.5 rounded-full text-[11px] border transition-colors duration-150 cursor-pointer ${
                        active
                          ? "bg-[var(--accent)] border-[var(--accent)] text-white"
                          : "bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-strong)]"
                      }`}
                    >
                      #{tag}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      </aside>

      {/* Middle Column: Snippet List */}
      <section className="w-76 shrink-0 border-r border-[var(--border-subtle)] bg-[#0f1118] flex flex-col min-h-0">
        <div className="p-2.5 border-b border-[var(--border-subtle)] flex items-center gap-2">
          <div className="relative flex-1">
            <Search className="w-3.5 h-3.5 text-[var(--text-muted)] absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              className="v-input !pl-8 !h-8 text-[12px]"
              placeholder="Search triggers or text..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
          </div>
          <button
            type="button"
            onClick={handleNewSnippet}
            title="New Snippet"
            className="v-btn v-btn-primary !h-8 !px-2.5 shrink-0"
          >
            <Plus className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 scroll-pane p-2 space-y-1.5">
          {filteredSnippets.length === 0 ? (
            <div className="text-center py-10 px-4 text-[var(--text-muted)] text-[12px]">
              No snippets match this filter.
            </div>
          ) : (
            filteredSnippets.map((s) => {
              const selected = draft.id === s.id;
              const sConflicts = conflictMap[s.id] ?? [];
              return (
                <div
                  key={s.id}
                  onClick={() => setSelectedId(s.id)}
                  className={`p-2.5 rounded-lg border transition-colors duration-150 cursor-pointer ${
                    selected
                      ? "bg-[var(--bg-elevated)] border-[var(--accent)]/60"
                      : "bg-[var(--bg-panel)]/70 border-[var(--border-subtle)] hover:bg-[var(--bg-elevated)]/70 hover:border-[var(--border-strong)]"
                  } ${!s.enabled ? "opacity-55" : ""}`}
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5">
                        <span className="text-[12.5px] font-medium text-[var(--text-primary)] truncate">
                          {s.label}
                        </span>
                        {sConflicts.length > 0 && (
                          <AlertTriangle
                            className="w-3.5 h-3.5 text-rose-400 shrink-0"
                            aria-label="Trigger conflict"
                          />
                        )}
                      </div>
                      <div className="flex flex-wrap gap-1 mt-1">
                        {s.triggers.slice(0, 3).map((t) => (
                          <code
                            key={t}
                            className="text-[11px] px-1.5 py-0.2 rounded bg-[#0a0b10] text-indigo-300 border border-[var(--border-subtle)] font-mono"
                          >
                            {t}
                          </code>
                        ))}
                        {s.triggers.length > 3 && (
                          <span className="text-[10.5px] text-[var(--text-muted)]">
                            +{s.triggers.length - 3}
                          </span>
                        )}
                      </div>
                    </div>

                    <button
                      type="button"
                      role="switch"
                      aria-checked={s.enabled}
                      data-checked={s.enabled}
                      onClick={(e) => {
                        e.stopPropagation();
                        api.toggleSnippet(s.id, !s.enabled).then(onRefresh);
                      }}
                      className="v-switch mt-0.5"
                      title={s.enabled ? "Disable snippet" : "Enable snippet"}
                    >
                      <span className="v-switch-thumb" />
                    </button>
                  </div>

                  <div className="mt-1.5 flex items-center justify-between text-[10.5px] text-[var(--text-muted)]">
                    <span className="uppercase tracking-wide">
                      {s.trigger_mode} · {s.body_type}
                    </span>
                    <span>{s.usage_count} uses</span>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </section>

      {/* Right Pane: Snippet Studio Editor + Preview + Live Test Sandbox */}
      <main className="flex-1 min-w-0 flex flex-col min-h-0 bg-[var(--bg-canvas)]">
        <div className="px-4 py-2.5 border-b border-[var(--border-subtle)] flex items-center justify-between gap-3 bg-[var(--bg-panel)]/50">
          <div className="flex items-center gap-2 min-w-0 flex-1">
            <input
              className="v-input !bg-transparent !border-transparent hover:!border-[var(--border-subtle)] focus-visible:!border-[var(--accent)] !text-[15px] !font-semibold !px-2 !py-1"
              placeholder="Untitled Snippet"
              value={draft.label}
              onChange={(e) =>
                setDraft((prev) => ({ ...prev, label: e.target.value }))
              }
            />
          </div>
          <div className="flex items-center gap-2 shrink-0">
            {saveFeedback && (
              <span className="text-[11.5px] text-emerald-400">
                {saveFeedback}
              </span>
            )}
            {draft.id && (
              <button
                type="button"
                onClick={handleOpenVersions}
                className="v-btn"
                title="Revision History"
              >
                <History className="w-3.5 h-3.5" />
                History
              </button>
            )}
            <button
              type="button"
              onClick={() => setShowSandbox((v) => !v)}
              className={`v-btn ${showSandbox ? "!border-[var(--accent)] text-indigo-300" : ""}`}
            >
              <FlaskConical className="w-3.5 h-3.5" />
              Sandbox
            </button>
            {draft.id && (
              <button
                type="button"
                onClick={handleDelete}
                className="v-btn v-btn-danger"
                title="Delete Snippet"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            )}
            <button
              type="button"
              onClick={handleSave}
              disabled={saving}
              className="v-btn v-btn-primary"
            >
              <Save className="w-3.5 h-3.5" />
              {saving ? "Saving..." : "Save"}
            </button>
          </div>
        </div>

        <div className="flex-1 scroll-pane p-4 space-y-4">
          {activeConflicts.length > 0 && (
            <div className="p-2.5 rounded-lg bg-rose-500/10 border border-rose-500/35 space-y-1">
              {activeConflicts.map((c, idx) => (
                <div
                  key={idx}
                  className="flex items-center gap-2 text-[12px] text-rose-200"
                >
                  <AlertTriangle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
                  <span className="font-semibold">
                    [{conflictBadgeLabel(c.kind)}]
                  </span>
                  <span>{c.message}</span>
                </div>
              ))}
            </div>
          )}

          {showVersions && (
            <div className="p-3 rounded-lg bg-[var(--bg-panel)] border border-[var(--border-strong)] space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-[12px] font-semibold">
                  Revision History ({versions.length})
                </span>
                <button
                  type="button"
                  onClick={() => setShowVersions(false)}
                  className="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
              {versions.length === 0 ? (
                <p className="text-[11.5px] text-[var(--text-muted)]">
                  No previous revisions yet. Saving edits automatically creates
                  snapshots.
                </p>
              ) : (
                <div className="space-y-1.5 max-h-40 scroll-pane">
                  {versions.map((v) => (
                    <div
                      key={v.id}
                      className="flex items-center justify-between gap-2 p-2 rounded bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
                    >
                      <div className="min-w-0 flex-1">
                        <div className="text-[11px] text-[var(--text-muted)]">
                          {new Date(v.saved_at).toLocaleString()}
                        </div>
                        <div className="text-[11.5px] font-mono truncate text-[var(--text-secondary)]">
                          {v.body}
                        </div>
                      </div>
                      <button
                        type="button"
                        onClick={() => handleRestoreVersion(v.id)}
                        className="v-btn !h-7 text-[11px]"
                      >
                        <RotateCcw className="w-3 h-3" />
                        Restore
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          {/* Triggers & Match Settings */}
          <div className="grid grid-cols-12 gap-3">
            <div className="col-span-7 space-y-1.5">
              <label className="text-[11px] font-medium text-[var(--text-secondary)]">
                Triggers (press Enter to add multiple)
              </label>
              <div className="flex flex-wrap items-center gap-1.5 p-1.5 rounded-lg bg-[#0e1017] border border-[var(--border-subtle)]">
                {draft.triggers.map((trig) => (
                  <span
                    key={trig}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-[var(--accent-soft)] text-indigo-200 border border-[var(--accent)]/35 font-mono text-[11.5px]"
                  >
                    {trig}
                    <button
                      type="button"
                      onClick={() => handleRemoveTrigger(trig)}
                      className="hover:text-white cursor-pointer"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  </span>
                ))}
                <input
                  className="flex-1 min-w-[120px] bg-transparent border-0 outline-none text-[12px] text-[var(--text-primary)] px-1 py-0.5 font-mono"
                  placeholder=";trigger"
                  value={triggerInput}
                  onChange={(e) => setTriggerInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === ",") {
                      e.preventDefault();
                      handleAddTrigger();
                    }
                  }}
                  onBlur={handleAddTrigger}
                />
              </div>
            </div>

            <div className="col-span-5 space-y-1.5">
              <label className="text-[11px] font-medium text-[var(--text-secondary)]">
                Trigger Mode
              </label>
              <div className="grid grid-cols-3 gap-1 p-1 rounded-lg bg-[#0e1017] border border-[var(--border-subtle)]">
                {(["instant", "word", "regex"] as TriggerMode[]).map((m) => (
                  <button
                    key={m}
                    type="button"
                    onClick={() =>
                      setDraft((prev) => ({ ...prev, trigger_mode: m }))
                    }
                    className={`h-7 rounded text-[11.5px] font-medium capitalize transition-colors duration-150 cursor-pointer ${
                      draft.trigger_mode === m
                        ? "bg-[var(--accent)] text-white"
                        : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    }`}
                  >
                    {m}
                  </button>
                ))}
              </div>
            </div>
          </div>

          {/* Folder, App Profile & Flags */}
          <div className="grid grid-cols-12 gap-3 items-end">
            <div className="col-span-4 space-y-1">
              <label className="text-[11px] font-medium text-[var(--text-secondary)]">
                Folder
              </label>
              <select
                className="v-select"
                value={draft.folder_id ?? ""}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    folder_id: e.target.value || null,
                  }))
                }
              >
                <option value="">Unassigned</option>
                {folders.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.name}
                  </option>
                ))}
              </select>
            </div>

            <div className="col-span-4 space-y-1">
              <label className="text-[11px] font-medium text-[var(--text-secondary)]">
                App Profile Rule
              </label>
              <select
                className="v-select"
                value={draft.app_profile_id ?? ""}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    app_profile_id: e.target.value || null,
                  }))
                }
              >
                <option value="">All Apps (Except Global Deny)</option>
                {profiles.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.mode})
                  </option>
                ))}
              </select>
            </div>

            <div className="col-span-4 flex items-center justify-between gap-2 pb-1.5 px-1">
              <label className="flex items-center gap-2 text-[12px] text-[var(--text-secondary)] cursor-pointer">
                <input
                  type="checkbox"
                  className="v-checkbox"
                  checked={draft.propagate_case}
                  onChange={(e) =>
                    setDraft((prev) => ({
                      ...prev,
                      propagate_case: e.target.checked,
                    }))
                  }
                />
                Smart Case
              </label>

              <label className="flex items-center gap-1.5 text-[11.5px] text-[var(--text-secondary)] cursor-pointer">
                <input
                  type="checkbox"
                  className="v-checkbox"
                  checked={draft.allow_shell}
                  onChange={(e) =>
                    setDraft((prev) => ({
                      ...prev,
                      allow_shell: e.target.checked,
                    }))
                  }
                />
                Shell
              </label>

              <label className="flex items-center gap-1.5 text-[11.5px] text-[var(--text-secondary)] cursor-pointer">
                <input
                  type="checkbox"
                  className="v-checkbox"
                  checked={draft.allow_http}
                  onChange={(e) =>
                    setDraft((prev) => ({
                      ...prev,
                      allow_http: e.target.checked,
                    }))
                  }
                />
                HTTP
              </label>
            </div>
          </div>

          {/* Body Type Tabs + Variable Insert Toolbar */}
          <div className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="inline-flex p-0.5 rounded-lg bg-[#0e1017] border border-[var(--border-subtle)]">
                {(
                  [
                    ["plain", "Plain Text", FileText],
                    ["markdown", "Markdown", Sparkles],
                    ["html", "HTML", Code2],
                    ["image", "Image Path", ImageIcon],
                  ] as [BodyType, string, typeof FileText][]
                ).map(([t, label, Icon]) => (
                  <button
                    key={t}
                    type="button"
                    onClick={() =>
                      setDraft((prev) => ({ ...prev, body_type: t }))
                    }
                    className={`inline-flex items-center gap-1.5 px-2.5 h-7 rounded text-[11.5px] font-medium transition-colors duration-150 cursor-pointer ${
                      draft.body_type === t
                        ? "bg-[var(--accent)] text-white"
                        : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    }`}
                  >
                    <Icon className="w-3 h-3" />
                    {label}
                  </button>
                ))}
              </div>

              <div className="flex flex-wrap items-center gap-1">
                {VARIABLE_TOKENS.map((v) => (
                  <button
                    key={v.label}
                    type="button"
                    title={v.hint}
                    onClick={() => handleInsertVariable(v.token)}
                    className="h-6 px-2 rounded text-[11px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:border-[var(--border-strong)] transition-colors duration-150 cursor-pointer"
                  >
                    + {v.label}
                  </button>
                ))}
              </div>
            </div>

            <textarea
              ref={bodyRef}
              rows={7}
              className="v-textarea font-mono text-[12.5px] leading-relaxed resize-y"
              placeholder={
                draft.body_type === "image"
                  ? "C:\\Users\\you\\Pictures\\signature.png"
                  : "Type your expansion template here. Use {{date:%Y-%m-%d}}, {{clipboard}}, {{form:name}}, or $|$ for cursor position..."
              }
              value={draft.body}
              onChange={(e) =>
                setDraft((prev) => ({ ...prev, body: e.target.value }))
              }
            />
          </div>

          {/* Live Output Preview */}
          <div className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-panel)] p-3 space-y-2">
            <div className="flex items-center justify-between text-[11px] font-medium text-[var(--text-secondary)]">
              <span className="flex items-center gap-1.5">
                <Eye className="w-3.5 h-3.5 text-indigo-400" />
                Live Resolved Preview
              </span>
              <div className="flex items-center gap-2 text-[var(--text-muted)]">
                {preview?.cursor_offset !== null &&
                  preview?.cursor_offset !== undefined && (
                    <span>Cursor @ char {preview.cursor_offset}</span>
                  )}
                {preview && preview.form_fields.length > 0 && (
                  <span className="text-indigo-300">
                    {preview.form_fields.length} form field(s)
                  </span>
                )}
              </div>
            </div>

            {preview?.warnings && preview.warnings.length > 0 && (
              <div className="text-[11px] text-amber-300 bg-amber-500/10 border border-amber-500/30 rounded px-2 py-1">
                {preview.warnings.join(" ")}
              </div>
            )}

            <pre className="m-0 p-2.5 rounded bg-[#0a0b10] border border-[var(--border-subtle)] text-[12px] font-mono whitespace-pre-wrap break-words text-[var(--text-primary)] max-h-36 scroll-pane">
              {preview?.rendered_plain || "(empty output)"}
            </pre>
          </div>

          {/* Tags & Notes */}
          <div className="grid grid-cols-12 gap-3">
            <div className="col-span-6 space-y-1">
              <label className="text-[11px] font-medium text-[var(--text-secondary)]">
                Tags
              </label>
              <div className="flex flex-wrap items-center gap-1 p-1.5 rounded-lg bg-[#0e1017] border border-[var(--border-subtle)]">
                {draft.tags.map((tag) => (
                  <span
                    key={tag}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-[var(--bg-elevated)] text-[11px] text-[var(--text-secondary)]"
                  >
                    #{tag}
                    <button
                      type="button"
                      onClick={() =>
                        setDraft((p) => ({
                          ...p,
                          tags: p.tags.filter((x) => x !== tag),
                        }))
                      }
                      className="hover:text-white cursor-pointer"
                    >
                      <X className="w-2.5 h-2.5" />
                    </button>
                  </span>
                ))}
                <input
                  className="flex-1 min-w-[90px] bg-transparent border-0 outline-none text-[12px] text-[var(--text-primary)] px-1"
                  placeholder="Add tag..."
                  value={tagInput}
                  onChange={(e) => setTagInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === ",") {
                      e.preventDefault();
                      handleAddTag();
                    }
                  }}
                />
              </div>
            </div>

            <div className="col-span-6 space-y-1">
              <label className="text-[11px] font-medium text-[var(--text-secondary)]">
                Notes
              </label>
              <input
                className="v-input"
                placeholder="Optional description shown in search"
                value={draft.notes}
                onChange={(e) =>
                  setDraft((prev) => ({ ...prev, notes: e.target.value }))
                }
              />
            </div>
          </div>

          {/* Collapsible Live Test Sandbox */}
          {showSandbox && (
            <div className="rounded-lg border border-[var(--accent)]/35 bg-[#101322] p-3 space-y-2">
              <div className="flex items-center justify-between">
                <span className="flex items-center gap-1.5 text-[12px] font-semibold text-indigo-200">
                  <Layers className="w-3.5 h-3.5 text-indigo-400" />
                  Live Test Sandbox (uses saved triggers)
                </span>
                {sandboxResult?.matched && (
                  <span className="text-[11px] text-emerald-300">
                    Expanded `{sandboxResult.trigger_used}` →{" "}
                    {sandboxResult.snippet_label}
                  </span>
                )}
              </div>
              <textarea
                rows={2}
                className="v-textarea font-mono text-[12px]"
                placeholder="Type any saved trigger here (e.g. ;date or btw + space or ::sum(4,9))..."
                value={sandboxText}
                onChange={(e) => handleSandboxChange(e.target.value)}
              />
            </div>
          )}
        </div>
      </main>
    </div>
  );
}
