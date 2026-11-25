import { useCallback, useEffect, useState } from "react";
import {
  BarChart3,
  FileCode2,
  FileUp,
  Settings as SettingsIcon,
  Shield,
} from "lucide-react";
import { api } from "./api/tauri";
import { Titlebar } from "./components/Titlebar";
import type { AppProfile, ConflictIssue, EngineStatus, Folder, Snippet } from "./types";
import { AnalyticsView } from "./views/AnalyticsView";
import { ImportExportView } from "./views/ImportExportView";
import { ProfilesView } from "./views/ProfilesView";
import { SettingsView } from "./views/SettingsView";
import { SnippetsView } from "./views/SnippetsView";
import { FormWindow } from "./windows/FormWindow";
import { PaletteWindow } from "./windows/PaletteWindow";

type NavTab = "snippets" | "profiles" | "analytics" | "import" | "settings";

function StudioApp() {
  const [tab, setTab] = useState<NavTab>("snippets");
  const [snippetFilter, setSnippetFilter] = useState<"all" | "conflicts">("all");
  const [folders, setFolders] = useState<Folder[]>([]);
  const [snippets, setSnippets] = useState<Snippet[]>([]);
  const [profiles, setProfiles] = useState<AppProfile[]>([]);
  const [conflicts, setConflicts] = useState<ConflictIssue[]>([]);
  const [status, setStatus] = useState<EngineStatus | null>(null);

  const refreshAll = useCallback(async () => {
    try {
      const [f, s, p, c, st] = await Promise.all([
        api.listFolders(),
        api.listSnippets(),
        api.listAppProfiles(),
        api.getConflicts(),
        api.getEngineStatus(),
      ]);
      setFolders(f);
      setSnippets(s);
      setProfiles(p);
      setConflicts(c);
      setStatus(st);
    } catch (err) {
      console.error("Failed to load Verbum state:", err);
    }
  }, []);

  useEffect(() => {
    refreshAll();
    const unlistenPromise = api.onEngineStatusChanged((nextStatus) => {
      setStatus(nextStatus);
    });
    return () => {
      unlistenPromise.then((u) => u());
    };
  }, [refreshAll]);

  const handleTogglePause = async () => {
    if (!status) return;
    const next = await api.setEnginePaused(!status.paused);
    setStatus(next);
  };

  const navItems: Array<{
    id: NavTab;
    label: string;
    icon: typeof FileCode2;
    badge?: number;
  }> = [
    { id: "snippets", label: "Snippets", icon: FileCode2 },
    { id: "profiles", label: "Profiles", icon: Shield },
    {
      id: "analytics",
      label: "Analytics",
      icon: BarChart3,
      badge: status?.pending_suggestions || undefined,
    },
    { id: "import", label: "Import", icon: FileUp },
    { id: "settings", label: "Settings", icon: SettingsIcon },
  ];

  return (
    <div className="w-screen h-screen flex flex-col overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <Titlebar
        status={status}
        onTogglePause={handleTogglePause}
        onOpenPalette={() => api.openQuickPalette()}
        onOpenConflicts={() => {
          setTab("snippets");
          setSnippetFilter("conflicts");
        }}
      />

      <div className="flex-1 min-h-0 flex overflow-hidden">
        {/* Primary Navigation Rail */}
        <nav className="w-16 shrink-0 border-r border-[var(--border-subtle)] bg-[#0b0d12] flex flex-col items-center py-3 gap-1.5">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  setTab(item.id);
                  if (item.id === "snippets") setSnippetFilter("all");
                }}
                className={`relative w-12 h-12 rounded-xl flex flex-col items-center justify-center gap-0.5 text-[10px] font-medium transition-colors duration-150 cursor-pointer ${
                  active
                    ? "bg-[var(--accent-soft)] text-indigo-200 border border-[var(--accent)]/40"
                    : "text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-elevated)] border border-transparent"
                }`}
              >
                <Icon className="w-4 h-4" />
                <span>{item.label}</span>
                {item.badge && item.badge > 0 && (
                  <span className="absolute top-1 right-1 min-w-[15px] h-[15px] px-1 rounded-full bg-amber-500 text-[#0c0d11] text-[9.5px] font-bold flex items-center justify-center">
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>

        {tab === "snippets" && (
          <SnippetsView
            folders={folders}
            snippets={snippets}
            profiles={profiles}
            conflicts={conflicts}
            initialFilter={snippetFilter}
            onRefresh={refreshAll}
          />
        )}
        {tab === "profiles" && (
          <ProfilesView profiles={profiles} onRefresh={refreshAll} />
        )}
        {tab === "analytics" && <AnalyticsView onRefresh={refreshAll} />}
        {tab === "import" && (
          <ImportExportView folders={folders} onRefresh={refreshAll} />
        )}
        {tab === "settings" && <SettingsView />}
      </div>
    </div>
  );
}

export function App() {
  const [hash, setHash] = useState(() => window.location.hash);

  useEffect(() => {
    const onHash = () => setHash(window.location.hash);
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  if (hash.startsWith("#/palette")) {
    return <PaletteWindow />;
  }
  if (hash.startsWith("#/form")) {
    return <FormWindow />;
  }
  return <StudioApp />;
}
