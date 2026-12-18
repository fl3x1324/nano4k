export interface ModelInfo {
  id: string;
  displayName: string;
  description: string;
  sizes: string[];
  aspectRatios: string[];
  maxReferenceImages: number;
  live: boolean;
  prices: Record<string, number>;
}

export interface ModelList {
  models: ModelInfo[];
  live: boolean;
  error: string | null;
}

export interface HistoryItem {
  id: string;
  createdAt: string;
  prompt: string;
  model: string;
  aspectRatio: string | null;
  imageSize: string | null;
  filePath: string;
  thumbPath: string | null;
  width: number;
  height: number;
  mimeType: string;
  bytes: number;
  costUsd: number | null;
  modelText: string | null;
  referencePaths: string[];
  durationMs: number;
}

export interface GenerateRequest {
  model: string;
  prompt: string;
  aspectRatio: string | null;
  imageSize: string | null;
  referencePaths: string[];
  outputFormat: OutputFormat;
}

export type OutputFormat = "png" | "jpeg";

export type KeySource = "keychain" | "env";

export interface KeyStatus {
  configured: boolean;
  source: KeySource | null;
  error: string | null;
}

export interface Settings {
  outputDir: string | null;
  defaultModel: string;
  defaultSize: string;
  defaultAspectRatio: string;
  outputFormat: OutputFormat;
  titleBar: TitleBarStyle;
}

export type TitleBarStyle = "custom" | "system";

export interface SettingsView extends Settings {
  resolvedOutputDir: string;
}

export type ErrorKind =
  | "missing_api_key"
  | "auth"
  | "invalid_request"
  | "rate_limited"
  | "server"
  | "blocked"
  | "no_image"
  | "network"
  | "timeout"
  | "bad_response"
  | "secret"
  | "storage"
  | "image"
  | "other";

export interface AppError {
  kind: ErrorKind;
  message: string;
}
