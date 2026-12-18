import { api as defaultApi, toAppError, type Api } from "./api";
import type {
  AppError,
  HistoryItem,
  KeyStatus,
  ModelInfo,
  OutputFormat,
  SettingsView,
  TitleBarStyle,
} from "./types";

export const DEFAULT_MODEL = "gemini-3-pro-image";
const FALLBACK_SIZES = ["1K", "2K", "4K"];
const FALLBACK_RATIOS = ["1:1", "2:3", "3:2", "3:4", "4:3", "4:5", "5:4", "9:16", "16:9", "21:9"];

export interface Toast {
  id: number;
  kind: "info" | "success" | "error";
  message: string;
}

/** Pick the size to keep when the model changes: same if allowed, else the largest. */
export function coerceSize(current: string, sizes: string[]): string {
  if (sizes.length === 0) return "";
  return sizes.includes(current) ? current : sizes[sizes.length - 1];
}

export function coerceRatio(current: string, ratios: string[]): string {
  if (current === "auto" || ratios.includes(current)) return current;
  return ratios.includes("16:9") ? "16:9" : (ratios[0] ?? "auto");
}

export class AppStore {
  // catalog
  models = $state<ModelInfo[]>([]);
  modelsLive = $state(false);
  modelsError = $state<string | null>(null);

  // form
  model = $state(DEFAULT_MODEL);
  size = $state("4K");
  aspect = $state("16:9");
  outputFormat = $state<OutputFormat>("png");
  prompt = $state("");
  references = $state<string[]>([]);

  // results
  history = $state<HistoryItem[]>([]);
  selectedId = $state<string | null>(null);
  historyQuery = $state("");

  // status
  generating = $state(false);
  genStartedAt = $state<number | null>(null);
  lastError = $state<AppError | null>(null);
  keyStatus = $state<KeyStatus | null>(null);
  settings = $state<SettingsView | null>(null);
  settingsOpen = $state(false);
  sessionCost = $state(0);
  toasts = $state<Toast[]>([]);

  currentModel = $derived(this.models.find((m) => m.id === this.model) ?? null);
  sizes = $derived(this.currentModel?.sizes ?? FALLBACK_SIZES);
  ratios = $derived(this.currentModel?.aspectRatios ?? FALLBACK_RATIOS);
  maxRefs = $derived(this.currentModel?.maxReferenceImages ?? 14);
  estimatedCost = $derived(this.currentModel?.prices[this.size || "1K"] ?? null);
  selected = $derived(
    this.history.find((h) => h.id === this.selectedId) ?? this.history[0] ?? null,
  );
  customTitleBar = $derived((this.settings?.titleBar ?? "custom") !== "system");
  canGenerate = $derived(
    this.prompt.trim().length > 0 && !this.generating && !!this.keyStatus?.configured,
  );

  private toastSeq = 0;
  private saveTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(private api: Api = defaultApi) {}

  async init() {
    const [settings, keyStatus] = await Promise.all([
      this.api.getSettings().catch(() => null),
      this.api.getKeyStatus().catch(() => null),
    ]);
    this.settings = settings;
    this.keyStatus = keyStatus;
    if (settings) {
      this.model = settings.defaultModel || DEFAULT_MODEL;
      this.size = settings.defaultSize || "4K";
      this.aspect = settings.defaultAspectRatio || "16:9";
      this.outputFormat = settings.outputFormat === "jpeg" ? "jpeg" : "png";
    }
    await Promise.all([this.loadModels(), this.loadHistory()]);
    if (!keyStatus?.configured) this.settingsOpen = true;
  }

  async loadModels() {
    try {
      const list = await this.api.listModels();
      this.models = list.models;
      this.modelsLive = list.live;
      this.modelsError = list.error;
    } catch (e) {
      this.modelsError = toAppError(e).message;
    }
    if (this.models.length && !this.models.some((m) => m.id === this.model)) {
      this.model = this.models.find((m) => m.id === DEFAULT_MODEL)?.id ?? this.models[0].id;
    }
    this.size = coerceSize(this.size, this.sizes);
    this.aspect = coerceRatio(this.aspect, this.ratios);
  }

  async loadHistory() {
    try {
      this.history = await this.api.listHistory(200, 0, this.historyQuery || null);
    } catch (e) {
      this.toast("error", `Couldn't load history: ${toAppError(e).message}`);
    }
  }

  async refreshKeyStatus() {
    this.keyStatus = await this.api.getKeyStatus();
  }

  setModel(id: string) {
    this.model = id;
    this.size = coerceSize(this.size, this.sizes);
    this.aspect = coerceRatio(this.aspect, this.ratios);
    this.persistDefaults();
  }

  setSize(s: string) {
    this.size = s;
    this.persistDefaults();
  }

  setAspect(r: string) {
    this.aspect = r;
    this.persistDefaults();
  }

  setOutputFormat(f: OutputFormat) {
    this.outputFormat = f;
    this.persistDefaults();
  }

  addReferences(paths: string[]) {
    const merged = [...this.references];
    for (const p of paths) if (!merged.includes(p)) merged.push(p);
    if (merged.length > this.maxRefs) {
      this.toast("info", `Up to ${this.maxRefs} reference images; extras were ignored.`);
    }
    this.references = merged.slice(0, this.maxRefs);
  }

  removeReference(path: string) {
    this.references = this.references.filter((p) => p !== path);
  }

  /** Load a past generation's settings back into the form. */
  reuse(item: HistoryItem) {
    this.prompt = item.prompt;
    if (this.models.some((m) => m.id === item.model)) this.model = item.model;
    if (item.imageSize) this.size = coerceSize(item.imageSize, this.sizes);
    this.aspect = coerceRatio(item.aspectRatio ?? "auto", this.ratios);
    this.references = [...item.referencePaths];
  }

  async generate() {
    if (!this.canGenerate) return;
    this.generating = true;
    this.genStartedAt = Date.now();
    this.lastError = null;
    try {
      const item = await this.api.generate({
        model: this.model,
        prompt: this.prompt.trim(),
        aspectRatio: this.aspect === "auto" ? null : this.aspect,
        imageSize: this.size || null,
        referencePaths: [...this.references],
        outputFormat: this.outputFormat,
      });
      this.history = [item, ...this.history];
      this.selectedId = item.id;
      this.sessionCost += item.costUsd ?? 0;
    } catch (e) {
      const err = toAppError(e);
      this.lastError = err;
      if (err.kind === "missing_api_key" || err.kind === "auth") this.settingsOpen = true;
    } finally {
      this.generating = false;
      this.genStartedAt = null;
    }
  }

  async deleteItem(item: HistoryItem, deleteFile: boolean) {
    try {
      await this.api.deleteHistory(item.id, deleteFile);
      this.history = this.history.filter((h) => h.id !== item.id);
      if (this.selectedId === item.id) this.selectedId = null;
    } catch (e) {
      this.toast("error", toAppError(e).message);
    }
  }

  async saveApiKey(key: string) {
    await this.api.setApiKey(key);
    await this.refreshKeyStatus();
    await this.loadModels();
  }

  async clearApiKey() {
    await this.api.clearApiKey();
    await this.refreshKeyStatus();
  }

  async setTitleBar(style: TitleBarStyle) {
    try {
      this.settings = await this.api.setTitleBar(style);
      // Some Linux compositors (e.g. KWin on Wayland) only drop their own
      // title bar for newly created windows.
      if (style === "custom" && /Linux/.test(navigator.userAgent)) {
        this.toast("info", "If the system title bar is still visible, restart nano4k.", 6000);
      }
    } catch (e) {
      this.toast("error", toAppError(e).message);
    }
  }

  async setOutputDir(dir: string | null) {
    if (!this.settings) return;
    this.settings = await this.api.saveSettings({ ...this.settings, outputDir: dir });
  }

  private persistDefaults() {
    if (!this.settings) return;
    if (this.saveTimer) clearTimeout(this.saveTimer);
    this.saveTimer = setTimeout(async () => {
      if (!this.settings) return;
      try {
        this.settings = await this.api.saveSettings({
          ...this.settings,
          defaultModel: this.model,
          defaultSize: this.size,
          defaultAspectRatio: this.aspect,
          outputFormat: this.outputFormat,
        });
      } catch {
        /* non-critical */
      }
    }, 400);
  }

  toast(kind: Toast["kind"], message: string, ttl = 4000) {
    const id = ++this.toastSeq;
    this.toasts = [...this.toasts, { id, kind, message }];
    setTimeout(() => (this.toasts = this.toasts.filter((t) => t.id !== id)), ttl);
  }
}

export const store = new AppStore();
