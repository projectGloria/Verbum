import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertTriangle,
  Copy,
  Minus,
  Pause,
  Play,
  Search,
  Sparkles,
  Square,
  X,
} from "lucide-react";
import type { EngineStatus } from "../types";

interface TitlebarProps {
  status: EngineStatus | null;
  onTogglePause: () => void;
  onOpenPalette: () => void;
  onOpenConflicts: () => void;
}

export function Titlebar({
  status,
  onTogglePause,
  onOpenPalette,
  onOpenConflicts,
}: TitlebarProps) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const win = getCurrentWindow();
    win.isMaximized().then(setMaximized).catch(() => {});
  }, []);

  const handleToggleMax = async () => {
    try {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      setMaximized(await win.isMaximized());
    } catch {
      // Ignore outside Tauri runtime (e.g. Vitest / browser preview)
    }
  };

  const handleMinimize = async () => {
    try {
      await getCurrentWindow().minimize();
    } catch {}
  };

  const handleClose = async () => {
    try {
      await getCurrentWindow().close();
    } catch {}
  };

  const paused = status?.paused ?? false;
  const conflictsCount = status?.conflicts_count ?? 0;

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={handleToggleMax}
      className="h-9 shrink-0 flex items-center justify-between px-3 border-b border-[var(--border-subtle)] bg-[#0b0c10]"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <div className="w-5 h-5 rounded-md bg-[var(--accent)] flex items-center justify-center shadow-sm">
          <Sparkles className="w-3 h-3 text-white" />
        </div>
        <span
          data-tauri-drag-region
          className="text-[12.5px] font-semibold tracking-tight text-[var(--text-primary)]"
        >
          Verbum
        </span>
        <span className="text-[11px] px-1.5 py-0.5 rounded bg-[var(--bg-elevated)] text-[var(--text-muted)] border border-[var(--border-subtle)]">
          {status?.active_triggers ?? 0} triggers
        </span>

        <button
          type="button"
          onClick={onTogglePause}
          title={paused ? "Resume expansion engine" : "Pause expansion engine"}
          className={`inline-flex items-center gap-1.5 h-6 px-2.5 rounded-full text-[11px] font-medium border transition-colors duration-150 cursor-pointer ${
            paused
              ? "bg-amber-500/12 text-amber-300 border-amber-500/35 hover:bg-amber-500/20"
              : "bg-emerald-500/12 text-emerald-300 border-emerald-500/35 hover:bg-emerald-500/20"
          }`}
        >
          {paused ? (
            <>
              <Pause className="w-3 h-3" /> Paused
            </>
          ) : (
            <>
              <Play className="w-3 h-3" /> Active
            </>
          )}
        </button>

        {conflictsCount > 0 && (
          <button
            type="button"
            onClick={onOpenConflicts}
            className="inline-flex items-center gap-1 h-6 px-2 rounded-full text-[11px] font-medium bg-rose-500/15 text-rose-300 border border-rose-500/35 hover:bg-rose-500/25 transition-colors duration-150 cursor-pointer"
          >
            <AlertTriangle className="w-3 h-3" />
            {conflictsCount} conflict{conflictsCount > 1 ? "s" : ""}
          </button>
        )}
      </div>

      <div className="flex items-center gap-1">
        <button
          type="button"
          onClick={onOpenPalette}
          title="Open Quick-Search Palette (Alt+Space)"
          className="h-6 px-2 mr-2 rounded flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition-colors duration-150 cursor-pointer"
        >
          <Search className="w-3 h-3" />
          <span>Quick Search</span>
          <kbd className="text-[10px] px-1 py-0.2 rounded bg-[#0c0d11] text-[var(--text-muted)] border border-[var(--border-subtle)]">
            Alt+Space
          </kbd>
        </button>

        <button
          type="button"
          aria-label="Minimize"
          onClick={handleMinimize}
          className="w-8 h-7 rounded flex items-center justify-center text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors duration-150 cursor-pointer"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          aria-label="Maximize"
          onClick={handleToggleMax}
          className="w-8 h-7 rounded flex items-center justify-center text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors duration-150 cursor-pointer"
        >
          {maximized ? (
            <Copy className="w-3 h-3" />
          ) : (
            <Square className="w-3 h-3" />
          )}
        </button>
        <button
          type="button"
          aria-label="Close"
          onClick={handleClose}
          className="w-8 h-7 rounded flex items-center justify-center text-[var(--text-secondary)] hover:bg-rose-600 hover:text-white transition-colors duration-150 cursor-pointer"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
}
