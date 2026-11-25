import { useEffect, useState } from "react";
import { BarChart3, Check, Lightbulb, Sparkles, X } from "lucide-react";
import { api } from "../api/tauri";
import type { AnalyticsSummary, PhraseSuggestion } from "../types";

interface AnalyticsViewProps {
  onRefresh: () => Promise<void>;
}

export function AnalyticsView({ onRefresh }: AnalyticsViewProps) {
  const [summary, setSummary] = useState<AnalyticsSummary | null>(null);
  const [suggestions, setSuggestions] = useState<PhraseSuggestion[]>([]);
  const [triggerDrafts, setTriggerDrafts] = useState<Record<string, string>>(
    {}
  );

  const loadData = async () => {
    const [a, s] = await Promise.all([
      api.getAnalytics(30),
      api.listSuggestions(),
    ]);
    setSummary(a);
    setSuggestions(s);
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleAccept = async (sug: PhraseSuggestion) => {
    const trig = (triggerDrafts[sug.id] || "").trim();
    if (!trig) return;
    await api.acceptSuggestion(sug.id, trig);
    await loadData();
    await onRefresh();
  };

  const handleDismiss = async (id: string) => {
    await api.dismissSuggestion(id);
    await loadData();
    await onRefresh();
  };

  const maxDaily = Math.max(
    1,
    ...(summary?.daily.map((d) => d.expansions) ?? [1])
  );

  return (
    <div className="flex-1 scroll-pane p-6 space-y-6">
      <div className="flex items-center gap-2.5">
        <BarChart3 className="w-5 h-5 text-indigo-400" />
        <div>
          <h2 className="text-[15px] font-semibold m-0">
            Analytics & Smart Suggestions
          </h2>
          <p className="text-[11.5px] text-[var(--text-muted)] m-0">
            Last 30 days of local expansion telemetry and privacy-safe repeated
            phrase suggestions.
          </p>
        </div>
      </div>

      {/* KPI Cards */}
      <div className="grid grid-cols-4 gap-3">
        {[
          {
            label: "Total Expansions",
            value: summary?.total_expansions ?? 0,
            sub: "30-day count",
          },
          {
            label: "Keystrokes Saved",
            value: summary?.total_chars_saved ?? 0,
            sub: "net characters",
          },
          {
            label: "Time Saved",
            value: `${(summary?.estimated_minutes_saved ?? 0).toFixed(1)} min`,
            sub: "est. @ 200 cpm",
          },
          {
            label: "Active Snippets",
            value: summary?.active_snippets ?? 0,
            sub: "ready to expand",
          },
        ].map((kpi) => (
          <div
            key={kpi.label}
            className="p-3.5 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)]"
          >
            <div className="text-[11px] text-[var(--text-muted)]">
              {kpi.label}
            </div>
            <div className="text-[20px] font-semibold mt-1 text-[var(--text-primary)]">
              {kpi.value}
            </div>
            <div className="text-[10.5px] text-[var(--text-secondary)] mt-0.5">
              {kpi.sub}
            </div>
          </div>
        ))}
      </div>

      {/* 30-day activity bar strip */}
      <div className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-3">
        <div className="text-[12.5px] font-semibold">Daily Activity</div>
        {!summary || summary.daily.length === 0 ? (
          <div className="text-[12px] text-[var(--text-muted)] py-6 text-center">
            Expand a few snippets to populate daily activity charts.
          </div>
        ) : (
          <div className="h-28 flex items-end gap-1.5 pt-2">
            {summary.daily.map((d) => {
              const pct = Math.max(8, Math.round((d.expansions / maxDaily) * 100));
              return (
                <div
                  key={d.day}
                  className="flex-1 flex flex-col items-center gap-1 group"
                  title={`${d.day}: ${d.expansions} expansions (${d.chars_saved} chars saved)`}
                >
                  <div
                    className="w-full max-w-[28px] rounded-t bg-[var(--accent)]/80 group-hover:bg-[var(--accent)] transition-all duration-150"
                    style={{ height: `${pct}%` }}
                  />
                  <span className="text-[9.5px] text-[var(--text-muted)] truncate max-w-full">
                    {d.day.slice(5)}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Top Snippets & Top Apps */}
      <div className="grid grid-cols-2 gap-4">
        <div className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-2.5">
          <div className="text-[12.5px] font-semibold">Top Snippets</div>
          {!summary || summary.top_snippets.length === 0 ? (
            <div className="text-[12px] text-[var(--text-muted)] py-4">
              No expansions recorded yet.
            </div>
          ) : (
            <div className="space-y-1.5">
              {summary.top_snippets.map((item) => (
                <div
                  key={item.snippet_id}
                  className="flex items-center justify-between text-[12px] py-1 border-b border-[var(--border-subtle)] last:border-0"
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <code className="px-1.5 py-0.5 rounded bg-[#0a0b10] text-indigo-300 font-mono text-[11px]">
                      {item.trigger}
                    </code>
                    <span className="truncate text-[var(--text-secondary)]">
                      {item.label}
                    </span>
                  </div>
                  <span className="text-[11px] text-[var(--text-muted)] shrink-0">
                    {item.count}× · {item.chars_saved} chars
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-2.5">
          <div className="text-[12.5px] font-semibold">Top Applications</div>
          {!summary || summary.top_apps.length === 0 ? (
            <div className="text-[12px] text-[var(--text-muted)] py-4">
              No app telemetry recorded yet.
            </div>
          ) : (
            <div className="space-y-1.5">
              {summary.top_apps.map((app) => (
                <div
                  key={app.app_exe}
                  className="flex items-center justify-between text-[12px] py-1 border-b border-[var(--border-subtle)] last:border-0"
                >
                  <span className="font-mono text-[11.5px] text-[var(--text-primary)]">
                    {app.app_exe || "unknown"}
                  </span>
                  <span className="text-[11px] text-[var(--text-muted)]">
                    {app.count}× · {app.chars_saved} chars
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Smart Suggestions Inbox */}
      <div className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-3">
        <div className="flex items-center gap-2">
          <Lightbulb className="w-4 h-4 text-amber-400" />
          <span className="text-[12.5px] font-semibold">
            Smart Suggestions ({suggestions.length})
          </span>
        </div>
        {suggestions.length === 0 ? (
          <div className="text-[12px] text-[var(--text-muted)] py-3">
            When you repeatedly type the same phrase outside protected apps,
            Verbum surfaces a one-click snippet suggestion here.
          </div>
        ) : (
          <div className="space-y-2">
            {suggestions.map((sug) => (
              <div
                key={sug.id}
                className="p-3 rounded-lg bg-[#0e1017] border border-[var(--border-subtle)] flex items-center justify-between gap-3"
              >
                <div className="min-w-0 flex-1">
                  <div className="text-[12.5px] text-[var(--text-primary)] truncate selectable">
                    "{sug.phrase}"
                  </div>
                  <div className="text-[11px] text-[var(--text-muted)] mt-0.5">
                    Typed {sug.occurrences} times
                  </div>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <input
                    className="v-input !w-28 font-mono !h-7 text-[11.5px]"
                    placeholder=";trigger"
                    value={triggerDrafts[sug.id] ?? ""}
                    onChange={(e) =>
                      setTriggerDrafts((prev) => ({
                        ...prev,
                        [sug.id]: e.target.value,
                      }))
                    }
                  />
                  <button
                    type="button"
                    onClick={() => handleAccept(sug)}
                    disabled={!(triggerDrafts[sug.id] || "").trim()}
                    className="v-btn v-btn-primary !h-7 text-[11.5px]"
                  >
                    <Sparkles className="w-3 h-3" />
                    <Check className="w-3 h-3" />
                    Create
                  </button>
                  <button
                    type="button"
                    onClick={() => handleDismiss(sug.id)}
                    className="v-btn !h-7 !px-2"
                    title="Dismiss suggestion"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
