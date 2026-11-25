import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { CornerDownLeft, Search, Sparkles, X } from "lucide-react";
import { api } from "../api/tauri";
import type { PreviewResult, Snippet } from "../types";

export function PaletteWindow() {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Snippet[]>([]);
  const [selectedIdx, setSelectedIdx] = useState(0);
  const [preview, setPreview] = useState<PreviewResult | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const loadResults = async (q: string) => {
    try {
      const list = await api.searchSnippets(q, 24);
      setResults(list);
      setSelectedIdx(0);
    } catch {}
  };

  useEffect(() => {
    loadResults("");
    const unlistenPromise = api.onPaletteOpened(() => {
      setQuery("");
      loadResults("");
      requestAnimationFrame(() => inputRef.current?.focus());
    });
    return () => {
      unlistenPromise.then((u) => u());
    };
  }, []);

  useEffect(() => {
    const timer = setTimeout(() => {
      loadResults(query);
    }, 60);
    return () => clearTimeout(timer);
  }, [query]);

  const selected = results[selectedIdx] ?? null;

  useEffect(() => {
    if (!selected) {
      setPreview(null);
      return;
    }
    api
      .previewSnippet({
        body: selected.body,
        bodyType: selected.body_type,
        allowShell: selected.allow_shell,
        allowHttp: selected.allow_http,
      })
      .then(setPreview)
      .catch(() => setPreview(null));
  }, [selected?.id]);

  const handleInsert = async (snippet: Snippet | null) => {
    if (!snippet) return;
    await api.paletteInsertSnippet(snippet.id);
  };

  const handleClose = async () => {
    await api.paletteClose();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      handleClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIdx((i) => Math.min(results.length - 1, i + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIdx((i) => Math.max(0, i - 1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      handleInsert(selected);
    }
  };

  return (
    <div
      onKeyDown={handleKeyDown}
      className="w-screen h-screen flex flex-col bg-[#0e1017] border border-[var(--border-strong)] overflow-hidden"
    >
      {/* Search Bar */}
      <div
        data-tauri-drag-region
        className="h-12 px-3.5 border-b border-[var(--border-subtle)] flex items-center gap-2.5 bg-[#12151f]"
      >
        <Search className="w-4 h-4 text-indigo-400 shrink-0" />
        <input
          ref={inputRef}
          autoFocus
          className="flex-1 bg-transparent border-0 outline-none text-[14px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
          placeholder="Search snippets by trigger, name, or content..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button
          type="button"
          onClick={handleClose}
          title="Close (Esc)"
          className="w-7 h-7 rounded flex items-center justify-center text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Split List & Preview */}
      <div className="flex-1 min-h-0 flex overflow-hidden">
        <div className="w-[54%] border-r border-[var(--border-subtle)] scroll-pane p-2 space-y-1">
          {results.length === 0 ? (
            <div className="text-center py-12 text-[12px] text-[var(--text-muted)]">
              No matching snippets
            </div>
          ) : (
            results.map((item, idx) => {
              const active = idx === selectedIdx;
              return (
                <button
                  key={item.id}
                  type="button"
                  onMouseEnter={() => setSelectedIdx(idx)}
                  onClick={() => handleInsert(item)}
                  className={`w-full text-left p-2 rounded-lg border transition-colors duration-100 cursor-pointer flex items-center justify-between gap-2 ${
                    active
                      ? "bg-[var(--accent-soft)] border-[var(--accent)]/60"
                      : "bg-transparent border-transparent hover:bg-[var(--bg-elevated)]"
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    <div className="text-[12.5px] font-medium text-[var(--text-primary)] truncate">
                      {item.label}
                    </div>
                    <div className="flex items-center gap-1.5 mt-0.5">
                      {item.triggers[0] && (
                        <code className="text-[10.5px] px-1.5 py-0.2 rounded bg-[#0a0b10] text-indigo-300 font-mono">
                          {item.triggers[0]}
                        </code>
                      )}
                      <span className="text-[10.5px] text-[var(--text-muted)] uppercase">
                        {item.trigger_mode}
                      </span>
                    </div>
                  </div>
                  {active && (
                    <CornerDownLeft className="w-3.5 h-3.5 text-indigo-300 shrink-0" />
                  )}
                </button>
              );
            })
          )}
        </div>

        <div className="w-[46%] flex flex-col min-h-0 p-3 bg-[#0b0d13]">
          {selected ? (
            <>
              <div className="flex items-center justify-between pb-2 border-b border-[var(--border-subtle)]">
                <span className="text-[12px] font-semibold truncate">
                  {selected.label}
                </span>
                <span className="text-[10.5px] px-1.5 py-0.5 rounded bg-[var(--bg-elevated)] text-[var(--text-muted)] uppercase">
                  {selected.body_type}
                </span>
              </div>
              <pre className="flex-1 scroll-pane m-0 mt-2.5 text-[12px] font-mono whitespace-pre-wrap break-words text-[var(--text-secondary)]">
                {preview?.rendered_plain ?? selected.body}
              </pre>
              {selected.notes && (
                <div className="pt-2 border-t border-[var(--border-subtle)] text-[11px] text-[var(--text-muted)] truncate">
                  {selected.notes}
                </div>
              )}
            </>
          ) : (
            <div className="flex-1 flex items-center justify-center text-[var(--text-muted)] text-[12px]">
              Select a snippet to preview
            </div>
          )}
        </div>
      </div>

      {/* Footer Hints */}
      <footer className="h-8 px-3 border-t border-[var(--border-subtle)] bg-[#12151f] flex items-center justify-between text-[11px] text-[var(--text-muted)]">
        <span className="flex items-center gap-1.5">
          <Sparkles className="w-3 h-3 text-indigo-400" />
          Verbum Quick Search
        </span>
        <div className="flex items-center gap-3">
          <span>↑↓ Navigate</span>
          <span>Enter Insert</span>
          <span>Esc Close</span>
        </div>
      </footer>
    </div>
  );
}
