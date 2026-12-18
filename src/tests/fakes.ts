import { vi } from "vitest";
import type { Api } from "../lib/api";
import type { HistoryItem, ModelInfo, SettingsView } from "../lib/types";

export const proModel: ModelInfo = {
  id: "gemini-3-pro-image",
  displayName: "Nano Banana Pro",
  description: "",
  sizes: ["1K", "2K", "4K"],
  aspectRatios: ["1:1", "3:2", "16:9", "9:16"],
  maxReferenceImages: 14,
  live: true,
  prices: { "1K": 0.134, "2K": 0.134, "4K": 0.24 },
};

export const flashModel: ModelInfo = {
  ...proModel,
  id: "gemini-3.1-flash-image",
  displayName: "Nano Banana 2",
  sizes: ["512", "1K", "2K", "4K"],
  aspectRatios: ["1:1", "16:9", "8:1"],
  prices: { "4K": 0.151 },
};

export const nb3Model: ModelInfo = {
  ...proModel,
  id: "gemini-nano-banana-3",
  displayName: "Nano Banana 3",
  sizes: ["1K", "2K", "4K", "8K"],
  aspectRatios: ["1:1", "16:9", "21:9", "8:1"],
  prices: { "4K": 0.113, "8K": 0.3402 },
};

export const legacyModel: ModelInfo = {
  ...proModel,
  id: "gemini-2.5-flash-image",
  displayName: "Nano Banana (legacy)",
  sizes: [],
  aspectRatios: ["1:1", "4:3"],
  maxReferenceImages: 3,
  prices: { "1K": 0.039 },
};

export const settings: SettingsView = {
  outputDir: null,
  defaultModel: "gemini-3-pro-image",
  defaultSize: "4K",
  defaultAspectRatio: "16:9",
  outputFormat: "png",
  titleBar: "custom",
  resolvedOutputDir: "/home/me/Pictures/nano4k",
};

export function historyItem(over: Partial<HistoryItem> = {}): HistoryItem {
  return {
    id: "h1",
    createdAt: "2026-12-18T10:00:00.000Z",
    prompt: "a fox",
    model: "gemini-3-pro-image",
    aspectRatio: "16:9",
    imageSize: "4K",
    filePath: "/out/fox.png",
    thumbPath: "/out/.thumbs/fox.jpg",
    width: 5504,
    height: 3072,
    mimeType: "image/png",
    bytes: 20_000_000,
    costUsd: 0.24,
    modelText: null,
    referencePaths: [],
    durationMs: 41_000,
    ...over,
  };
}

/** A fully-stubbed Api; override individual methods per test. */
export function fakeApi(over: Partial<Api> = {}): Api {
  return {
    getKeyStatus: vi.fn().mockResolvedValue({ configured: true, source: "keychain", error: null }),
    setApiKey: vi.fn().mockResolvedValue(undefined),
    clearApiKey: vi.fn().mockResolvedValue(undefined),
    listModels: vi.fn().mockResolvedValue({ models: [proModel, nb3Model, flashModel, legacyModel], live: true, error: null }),
    generate: vi.fn().mockResolvedValue(historyItem({ id: "new" })),
    listHistory: vi.fn().mockResolvedValue([]),
    deleteHistory: vi.fn().mockResolvedValue(undefined),
    totalCost: vi.fn().mockResolvedValue(0),
    getSettings: vi.fn().mockResolvedValue(settings),
    saveSettings: vi.fn().mockImplementation(async (s) => ({ ...s, resolvedOutputDir: "/x" })),
    revealInFolder: vi.fn().mockResolvedValue(undefined),
    openPath: vi.fn().mockResolvedValue(undefined),
    openOutputDir: vi.fn().mockResolvedValue(undefined),
    exportImage: vi.fn().mockResolvedValue(undefined),
    copyImage: vi.fn().mockResolvedValue(undefined),
    setTitleBar: vi.fn().mockImplementation(async (titleBar) => ({ ...settings, titleBar })),
    ...over,
  };
}
