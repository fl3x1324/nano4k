import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import type {
  AppError,
  GenerateRequest,
  HistoryItem,
  KeyStatus,
  ModelList,
  Settings,
  SettingsView,
  TitleBarStyle,
} from "./types";

/** Normalize anything thrown by invoke() into an AppError. */
export function toAppError(e: unknown): AppError {
  if (e && typeof e === "object" && "kind" in e && "message" in e) {
    return e as AppError;
  }
  if (typeof e === "string") return { kind: "other", message: e };
  if (e instanceof Error) return { kind: "other", message: e.message };
  return { kind: "other", message: String(e) };
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toAppError(e);
  }
}

export const api = {
  getKeyStatus: () => call<KeyStatus>("get_key_status"),
  setApiKey: (key: string) => call<void>("set_api_key", { key }),
  clearApiKey: () => call<void>("clear_api_key"),
  listModels: () => call<ModelList>("list_models"),
  generate: (request: GenerateRequest) => call<HistoryItem>("generate", { request }),
  listHistory: (limit = 200, offset = 0, query: string | null = null) =>
    call<HistoryItem[]>("list_history", { limit, offset, query }),
  deleteHistory: (id: string, deleteFile: boolean) =>
    call<void>("delete_history", { id, deleteFile }),
  totalCost: () => call<number>("total_cost"),
  getSettings: () => call<SettingsView>("get_settings"),
  saveSettings: (settings: Settings) => call<SettingsView>("save_settings", { settings }),
  revealInFolder: (path: string) => call<void>("reveal_in_folder", { path }),
  openPath: (path: string) => call<void>("open_path", { path }),
  openOutputDir: () => call<void>("open_output_dir"),
  exportImage: (src: string, dest: string) => call<void>("export_image", { src, dest }),
  copyImage: (path: string) => call<void>("copy_image", { path }),
  setTitleBar: (style: TitleBarStyle) => call<SettingsView>("set_title_bar", { style }),
};

export type Api = typeof api;

/** URL the webview can load for a local file (asset protocol). */
export function fileUrl(path: string): string {
  return convertFileSrc(path);
}
