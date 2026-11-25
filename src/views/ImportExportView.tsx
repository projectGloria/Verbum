import { useState, type ChangeEvent } from "react";
import { Download, FileUp, Upload } from "lucide-react";
import { api } from "../api/tauri";
import type { Folder, ImportReport } from "../types";

interface ImportExportViewProps {
  folders: Folder[];
  onRefresh: () => Promise<void>;
}

export function ImportExportView({
  folders,
  onRefresh,
}: ImportExportViewProps) {
  const [espansoYaml, setEspansoYaml] = useState("");
  const [targetFolder, setTargetFolder] = useState<string>("");
  const [report, setReport] = useState<ImportReport | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [verbumYaml, setVerbumYaml] = useState("");
  const [exportFolder, setExportFolder] = useState<string>("");

  const handleFileUpload = async (
    e: ChangeEvent<HTMLInputElement>,
    setter: (val: string) => void
  ) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setter(await file.text());
  };

  const handleEspansoImport = async (dryRun: boolean) => {
    setErrorMsg(null);
    try {
      const res = await api.importEspansoYaml(
        espansoYaml,
        targetFolder || null,
        dryRun
      );
      setReport(res);
      if (!dryRun) {
        await onRefresh();
      }
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleExportPack = async () => {
    setErrorMsg(null);
    const yaml = await api.exportVerbumPack(exportFolder || null);
    setVerbumYaml(yaml);
    const blob = new Blob([yaml], { type: "text/yaml;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "verbum-pack.yaml";
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleImportPack = async () => {
    setErrorMsg(null);
    try {
      const res = await api.importVerbumPack(verbumYaml);
      setReport(res);
      await onRefresh();
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  return (
    <div className="flex-1 scroll-pane p-6">
      <div className="max-w-4xl space-y-6">
        <div className="flex items-center gap-2.5">
          <FileUp className="w-5 h-5 text-indigo-400" />
          <div>
            <h2 className="text-[15px] font-semibold m-0">
              Espanso Import & Verbum Packs
            </h2>
            <p className="text-[11.5px] text-[var(--text-muted)] m-0">
              Migrate existing Espanso v2 match YAML files or export/import
              Verbum YAML packs.
            </p>
          </div>
        </div>

        {errorMsg && (
          <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/35 text-rose-200 text-[12px]">
            {errorMsg}
          </div>
        )}

        {report && (
          <div className="p-3 rounded-lg bg-emerald-500/10 border border-emerald-500/35 text-[12px] space-y-1">
            <div className="font-semibold text-emerald-300">
              Imported: {report.imported} · Skipped: {report.skipped}
            </div>
            {report.warnings.length > 0 && (
              <ul className="m-0 pl-4 text-amber-200 space-y-0.5">
                {report.warnings.map((w, i) => (
                  <li key={i}>{w}</li>
                ))}
              </ul>
            )}
          </div>
        )}

        <div className="grid grid-cols-2 gap-5">
          {/* Espanso YAML Import */}
          <div className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="text-[13px] font-semibold m-0">
                Espanso v2 YAML Importer
              </h3>
              <label className="v-btn !h-7 text-[11.5px] cursor-pointer">
                <Upload className="w-3.5 h-3.5" />
                Load .yml
                <input
                  type="file"
                  accept=".yml,.yaml"
                  className="hidden"
                  onChange={(e) => handleFileUpload(e, setEspansoYaml)}
                />
              </label>
            </div>

            <select
              className="v-select"
              value={targetFolder}
              onChange={(e) => setTargetFolder(e.target.value)}
            >
              <option value="">Import into Unassigned</option>
              {folders.map((f) => (
                <option key={f.id} value={f.id}>
                  Folder: {f.name}
                </option>
              ))}
            </select>

            <textarea
              rows={10}
              className="v-textarea font-mono text-[11.5px]"
              placeholder={`matches:\n  - trigger: ":hi"\n    replace: "Hello {{clipboard}}"`}
              value={espansoYaml}
              onChange={(e) => setEspansoYaml(e.target.value)}
            />

            <div className="flex justify-end gap-2">
              <button
                type="button"
                disabled={!espansoYaml.trim()}
                onClick={() => handleEspansoImport(true)}
                className="v-btn"
              >
                Dry Run
              </button>
              <button
                type="button"
                disabled={!espansoYaml.trim()}
                onClick={() => handleEspansoImport(false)}
                className="v-btn v-btn-primary"
              >
                Import Snippets
              </button>
            </div>
          </div>

          {/* Verbum Pack Export / Import */}
          <div className="p-4 rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="text-[13px] font-semibold m-0">
                Verbum YAML Pack (.verbum.yaml)
              </h3>
              <label className="v-btn !h-7 text-[11.5px] cursor-pointer">
                <Upload className="w-3.5 h-3.5" />
                Load Pack
                <input
                  type="file"
                  accept=".yml,.yaml"
                  className="hidden"
                  onChange={(e) => handleFileUpload(e, setVerbumYaml)}
                />
              </label>
            </div>

            <div className="flex gap-2">
              <select
                className="v-select flex-1"
                value={exportFolder}
                onChange={(e) => setExportFolder(e.target.value)}
              >
                <option value="">Export Entire Library</option>
                {folders.map((f) => (
                  <option key={f.id} value={f.id}>
                    Export Folder: {f.name}
                  </option>
                ))}
              </select>
              <button
                type="button"
                onClick={handleExportPack}
                className="v-btn shrink-0"
              >
                <Download className="w-3.5 h-3.5" />
                Export
              </button>
            </div>

            <textarea
              rows={10}
              className="v-textarea font-mono text-[11.5px]"
              placeholder="Paste a Verbum YAML pack to import or click Export..."
              value={verbumYaml}
              onChange={(e) => setVerbumYaml(e.target.value)}
            />

            <div className="flex justify-end">
              <button
                type="button"
                disabled={!verbumYaml.trim()}
                onClick={handleImportPack}
                className="v-btn v-btn-primary"
              >
                Import Verbum Pack
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
