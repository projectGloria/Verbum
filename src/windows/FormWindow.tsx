import { useEffect, useState, type FormEvent, type KeyboardEvent } from "react";
import { Send, Sparkles, X } from "lucide-react";
import { api } from "../api/tauri";
import type { FormRequestPayload, PreviewResult } from "../types";

export function FormWindow() {
  const [payload, setPayload] = useState<FormRequestPayload | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const [preview, setPreview] = useState<PreviewResult | null>(null);

  useEffect(() => {
    const unlistenPromise = api.onFormOpen((req) => {
      setPayload(req);
      const initial: Record<string, string> = {};
      for (const f of req.fields) {
        initial[f.name] = f.default_value;
      }
      setValues(initial);
    });
    return () => {
      unlistenPromise.then((u) => u());
    };
  }, []);

  useEffect(() => {
    if (!payload) return;
    const timer = setTimeout(() => {
      api
        .previewSnippet({
          body: payload.body_template,
          bodyType: payload.body_type,
          formValues: values,
        })
        .then(setPreview)
        .catch(() => {});
    }, 80);
    return () => clearTimeout(timer);
  }, [payload, values]);

  const handleSubmit = async (e?: FormEvent) => {
    e?.preventDefault();
    if (!payload) return;
    await api.formSubmit(payload.request_id, values);
    setPayload(null);
  };

  const handleCancel = async () => {
    if (!payload) return;
    await api.formCancel(payload.request_id);
    setPayload(null);
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      handleCancel();
    } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      handleSubmit();
    }
  };

  return (
    <div
      onKeyDown={handleKeyDown}
      className="w-screen h-screen flex flex-col bg-[#0e1017] border border-[var(--border-strong)] overflow-hidden"
    >
      <header
        data-tauri-drag-region
        className="h-10 px-3.5 border-b border-[var(--border-subtle)] bg-[#12151f] flex items-center justify-between"
      >
        <div data-tauri-drag-region className="flex items-center gap-2">
          <Sparkles className="w-4 h-4 text-indigo-400" />
          <span className="text-[13px] font-semibold">
            {payload?.snippet_label ?? "Verbum Form"}
          </span>
          {payload?.trigger_used && (
            <code className="text-[11px] px-1.5 py-0.2 rounded bg-[#0a0b10] text-indigo-300 font-mono">
              {payload.trigger_used}
            </code>
          )}
        </div>
        <button
          type="button"
          onClick={handleCancel}
          className="w-7 h-7 rounded flex items-center justify-center text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
        >
          <X className="w-4 h-4" />
        </button>
      </header>

      <form
        onSubmit={handleSubmit}
        className="flex-1 min-h-0 flex flex-col overflow-hidden"
      >
        <div className="flex-1 scroll-pane p-4 space-y-3">
          {!payload ? (
            <div className="text-center py-12 text-[var(--text-muted)]">
              Waiting for form request...
            </div>
          ) : (
            payload.fields.map((field, idx) => (
              <div key={field.name} className="space-y-1">
                <label className="text-[11.5px] font-medium text-[var(--text-secondary)] flex items-center gap-1">
                  <span>{field.label}</span>
                  {field.required && <span className="text-rose-400">*</span>}
                </label>

                {field.field_type === "multiline" ? (
                  <textarea
                    rows={3}
                    autoFocus={idx === 0}
                    required={field.required}
                    className="v-textarea"
                    value={values[field.name] ?? ""}
                    onChange={(e) =>
                      setValues((p) => ({
                        ...p,
                        [field.name]: e.target.value,
                      }))
                    }
                  />
                ) : field.field_type === "select" ? (
                  <select
                    autoFocus={idx === 0}
                    className="v-select"
                    value={values[field.name] ?? ""}
                    onChange={(e) =>
                      setValues((p) => ({
                        ...p,
                        [field.name]: e.target.value,
                      }))
                    }
                  >
                    {field.options.map((opt) => (
                      <option key={opt} value={opt}>
                        {opt}
                      </option>
                    ))}
                  </select>
                ) : field.field_type === "checkbox" ? (
                  <label className="flex items-center gap-2 text-[12.5px] cursor-pointer pt-0.5">
                    <input
                      type="checkbox"
                      className="v-checkbox"
                      checked={(values[field.name] ?? "false") === "true"}
                      onChange={(e) =>
                        setValues((p) => ({
                          ...p,
                          [field.name]: e.target.checked ? "true" : "false",
                        }))
                      }
                    />
                    <span>Enabled</span>
                  </label>
                ) : (
                  <input
                    type={
                      field.field_type === "date"
                        ? "date"
                        : field.field_type === "number"
                          ? "number"
                          : "text"
                    }
                    autoFocus={idx === 0}
                    required={field.required}
                    className="v-input"
                    value={values[field.name] ?? ""}
                    onChange={(e) =>
                      setValues((p) => ({
                        ...p,
                        [field.name]: e.target.value,
                      }))
                    }
                  />
                )}
              </div>
            ))
          )}

          {preview && (
            <div className="pt-2 border-t border-[var(--border-subtle)] space-y-1">
              <div className="text-[11px] text-[var(--text-muted)]">
                Output Preview
              </div>
              <pre className="m-0 p-2.5 rounded bg-[#0a0b10] border border-[var(--border-subtle)] text-[11.5px] font-mono whitespace-pre-wrap break-words text-[var(--text-secondary)] max-h-24 scroll-pane">
                {preview.rendered_plain}
              </pre>
            </div>
          )}
        </div>

        <footer className="h-12 px-4 border-t border-[var(--border-subtle)] bg-[#12151f] flex items-center justify-between">
          <span className="text-[11px] text-[var(--text-muted)]">
            Ctrl+Enter to insert · Esc to cancel
          </span>
          <div className="flex items-center gap-2">
            <button type="button" onClick={handleCancel} className="v-btn">
              Cancel
            </button>
            <button type="submit" className="v-btn v-btn-primary">
              <Send className="w-3.5 h-3.5" />
              Insert
            </button>
          </div>
        </footer>
      </form>
    </div>
  );
}
