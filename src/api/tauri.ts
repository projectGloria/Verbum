import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AnalyticsSummary,
  AppProfile,
  AppProfileInput,
  AppSettings,
  BodyType,
  ConflictIssue,
  EngineStatus,
  Folder,
  FolderInput,
  FormRequestPayload,
  ImportReport,
  PhraseSuggestion,
  PreviewResult,
  SandboxResponse,
  Snippet,
  SnippetInput,
  SnippetVersion,
} from "../types";

export const api = {
  listFolders: () => invoke<Folder[]>("list_folders"),
  saveFolder: (input: FolderInput) => invoke<Folder>("save_folder", { input }),
  deleteFolder: (id: string) => invoke<void>("delete_folder", { id }),

  listSnippets: () => invoke<Snippet[]>("list_snippets"),
  getSnippet: (id: string) => invoke<Snippet>("get_snippet", { id }),
  saveSnippet: (input: SnippetInput) => invoke<Snippet>("save_snippet", { input }),
  deleteSnippet: (id: string) => invoke<void>("delete_snippet", { id }),
  toggleSnippet: (id: string, enabled: boolean) =>
    invoke<Snippet>("toggle_snippet", { id, enabled }),
  searchSnippets: (query: string, limit = 30) =>
    invoke<Snippet[]>("search_snippets", { query, limit }),

  getSnippetVersions: (snippetId: string) =>
    invoke<SnippetVersion[]>("get_snippet_versions", { snippetId }),
  restoreSnippetVersion: (versionId: string) =>
    invoke<Snippet>("restore_snippet_version", { versionId }),
  getConflicts: () => invoke<ConflictIssue[]>("get_conflicts"),

  listAppProfiles: () => invoke<AppProfile[]>("list_app_profiles"),
  saveAppProfile: (input: AppProfileInput) =>
    invoke<AppProfile>("save_app_profile", { input }),
  deleteAppProfile: (id: string) => invoke<void>("delete_app_profile", { id }),

  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<void>("save_settings", { settings }),

  getEngineStatus: () => invoke<EngineStatus>("get_engine_status"),
  setEnginePaused: (paused: boolean) =>
    invoke<EngineStatus>("set_engine_paused", { paused }),

  previewSnippet: (params: {
    body: string;
    bodyType: BodyType;
    allowShell?: boolean;
    allowHttp?: boolean;
    formValues?: Record<string, string>;
  }) =>
    invoke<PreviewResult>("preview_snippet", {
      body: params.body,
      bodyType: params.bodyType,
      allowShell: params.allowShell ?? false,
      allowHttp: params.allowHttp ?? false,
      formValues: params.formValues,
    }),

  sandboxType: (text: string, reset: boolean) =>
    invoke<SandboxResponse>("sandbox_type", { text, reset }),

  openQuickPalette: () => invoke<void>("open_quick_palette"),
  paletteInsertSnippet: (snippetId: string) =>
    invoke<void>("palette_insert_snippet", { snippetId }),
  paletteClose: () => invoke<void>("palette_close"),

  formSubmit: (requestId: string, values: Record<string, string>) =>
    invoke<void>("form_submit", { input: { request_id: requestId, values } }),
  formCancel: (requestId: string) =>
    invoke<void>("form_cancel", { requestId }),

  getAnalytics: (days = 30) => invoke<AnalyticsSummary>("get_analytics", { days }),
  listSuggestions: () => invoke<PhraseSuggestion[]>("list_suggestions"),
  acceptSuggestion: (id: string, trigger: string, label?: string) =>
    invoke<Snippet>("accept_suggestion", { id, trigger, label }),
  dismissSuggestion: (id: string) => invoke<void>("dismiss_suggestion", { id }),

  importEspansoYaml: (
    yamlContent: string,
    folderId: string | null,
    dryRun: boolean
  ) =>
    invoke<ImportReport>("import_espanso_yaml_cmd", {
      yamlContent,
      folderId,
      dryRun,
    }),
  exportVerbumPack: (folderId: string | null) =>
    invoke<string>("export_verbum_pack_cmd", { folderId }),
  importVerbumPack: (yamlContent: string) =>
    invoke<ImportReport>("import_verbum_pack_cmd", { yamlContent }),
  openDataFolder: () => invoke<string>("open_data_folder"),

  onEngineStatusChanged: (cb: (status: EngineStatus) => void): Promise<UnlistenFn> =>
    listen<EngineStatus>("engine:status-changed", (e) => cb(e.payload)),
  onFormOpen: (cb: (payload: FormRequestPayload) => void): Promise<UnlistenFn> =>
    listen<FormRequestPayload>("form:open", (e) => cb(e.payload)),
  onPaletteOpened: (cb: () => void): Promise<UnlistenFn> =>
    listen("palette:opened", () => cb()),
};
