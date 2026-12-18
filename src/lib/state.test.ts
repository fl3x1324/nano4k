import { describe, expect, it, vi } from "vitest";
import { AppStore, coerceRatio, coerceSize } from "./state.svelte";
import { fakeApi, historyItem, proModel } from "../tests/fakes";

describe("coercion helpers", () => {
  it("keeps or upgrades size", () => {
    expect(coerceSize("2K", ["1K", "2K", "4K"])).toBe("2K");
    expect(coerceSize("4K", ["1K"])).toBe("1K");
    expect(coerceSize("4K", [])).toBe("");
  });
  it("keeps auto and valid ratios", () => {
    expect(coerceRatio("auto", ["1:1"])).toBe("auto");
    expect(coerceRatio("8:1", ["1:1", "16:9"])).toBe("16:9");
    expect(coerceRatio("8:1", ["1:1"])).toBe("1:1");
  });
});

describe("AppStore", () => {
  it("init loads defaults, models, history", async () => {
    const api = fakeApi({ listHistory: vi.fn().mockResolvedValue([historyItem()]) });
    const s = new AppStore(api);
    await s.init();
    expect(s.model).toBe("gemini-3-pro-image");
    expect(s.size).toBe("4K");
    expect(s.models).toHaveLength(4);
    expect(s.outputFormat).toBe("png");
    expect(s.selected?.id).toBe("h1");
    expect(s.estimatedCost).toBe(0.24);
    expect(s.settingsOpen).toBe(false);
  });

  it("opens settings when no key is configured", async () => {
    const api = fakeApi({
      getKeyStatus: vi.fn().mockResolvedValue({ configured: false, source: null, error: null }),
    });
    const s = new AppStore(api);
    await s.init();
    expect(s.settingsOpen).toBe(true);
    s.prompt = "x";
    expect(s.canGenerate).toBe(false);
  });

  it("falls back to an available model if saved default vanished", async () => {
    const api = fakeApi({
      getSettings: vi.fn().mockResolvedValue({
        outputDir: null,
        defaultModel: "gemini-removed",
        defaultSize: "4K",
        defaultAspectRatio: "16:9",
        resolvedOutputDir: "/x",
      }),
    });
    const s = new AppStore(api);
    await s.init();
    expect(s.model).toBe("gemini-3-pro-image");
  });

  it("switching to legacy model clears size and fixes ratio", async () => {
    const s = new AppStore(fakeApi());
    await s.init();
    s.setModel("gemini-2.5-flash-image");
    expect(s.size).toBe("");
    expect(s.aspect).toBe("1:1");
    s.setModel("gemini-3-pro-image");
    expect(s.size).toBe("4K");
  });

  it("generate sends the request and prepends the result", async () => {
    const api = fakeApi();
    const s = new AppStore(api);
    await s.init();
    s.prompt = "  a fox in snow ";
    s.aspect = "auto";
    s.references = ["/r.png"];
    await s.generate();
    expect(api.generate).toHaveBeenCalledWith({
      model: "gemini-3-pro-image",
      prompt: "a fox in snow",
      aspectRatio: null,
      imageSize: "4K",
      referencePaths: ["/r.png"],
      outputFormat: "png",
    });
    expect(s.history[0].id).toBe("new");
    expect(s.selected?.id).toBe("new");
    expect(s.sessionCost).toBeCloseTo(0.24);
    expect(s.generating).toBe(false);
  });

  it("8K is offered only by Nano Banana 3 and falls back when switching away", async () => {
    const s = new AppStore(fakeApi());
    await s.init();
    expect(s.sizes).not.toContain("8K");
    s.setModel("gemini-nano-banana-3");
    s.setSize("8K");
    expect(s.estimatedCost).toBeCloseTo(0.3402);
    s.setModel("gemini-3-pro-image");
    expect(s.size).toBe("4K");
  });

  it("output format is sent and persisted", async () => {
    vi.useFakeTimers();
    const api = fakeApi();
    const s = new AppStore(api);
    await s.init();
    s.setOutputFormat("jpeg");
    await vi.advanceTimersByTimeAsync(500);
    expect(api.saveSettings).toHaveBeenCalledWith(expect.objectContaining({ outputFormat: "jpeg" }));
    vi.useRealTimers();
    s.prompt = "x";
    await s.generate();
    expect(api.generate).toHaveBeenCalledWith(expect.objectContaining({ outputFormat: "jpeg" }));
  });

  it("title bar style is applied via the backend", async () => {
    const api = fakeApi();
    const s = new AppStore(api);
    await s.init();
    expect(s.customTitleBar).toBe(true);
    await s.setTitleBar("system");
    expect(api.setTitleBar).toHaveBeenCalledWith("system");
    expect(s.customTitleBar).toBe(false);
  });

  it("persisting defaults keeps unrelated settings like the title bar", async () => {
    vi.useFakeTimers();
    const api = fakeApi();
    const s = new AppStore(api);
    await s.init();
    await s.setTitleBar("system");
    s.setSize("2K");
    await vi.advanceTimersByTimeAsync(500);
    expect(api.saveSettings).toHaveBeenCalledWith(expect.objectContaining({ titleBar: "system", defaultSize: "2K" }));
    vi.useRealTimers();
  });

  it("generate surfaces errors and opens settings on auth failure", async () => {
    const api = fakeApi({
      generate: vi.fn().mockRejectedValue({ kind: "auth", message: "API key not valid" }),
    });
    const s = new AppStore(api);
    await s.init();
    s.prompt = "x";
    await s.generate();
    expect(s.lastError?.kind).toBe("auth");
    expect(s.settingsOpen).toBe(true);
    expect(s.generating).toBe(false);
  });

  it("does not generate with an empty prompt", async () => {
    const api = fakeApi();
    const s = new AppStore(api);
    await s.init();
    s.prompt = "   ";
    await s.generate();
    expect(api.generate).not.toHaveBeenCalled();
  });

  it("dedupes and caps references", async () => {
    const s = new AppStore(fakeApi({
      listModels: vi.fn().mockResolvedValue({ models: [{ ...proModel, maxReferenceImages: 2 }], live: true, error: null }),
    }));
    await s.init();
    s.addReferences(["/a.png", "/a.png", "/b.png", "/c.png"]);
    expect(s.references).toEqual(["/a.png", "/b.png"]);
    s.removeReference("/a.png");
    expect(s.references).toEqual(["/b.png"]);
  });

  it("reuse loads a past item into the form", async () => {
    const s = new AppStore(fakeApi());
    await s.init();
    s.reuse(historyItem({ prompt: "old", model: "gemini-3.1-flash-image", aspectRatio: "8:1", imageSize: "512", referencePaths: ["/z.png"] }));
    expect(s.prompt).toBe("old");
    expect(s.model).toBe("gemini-3.1-flash-image");
    expect(s.size).toBe("512");
    expect(s.aspect).toBe("8:1");
    expect(s.references).toEqual(["/z.png"]);
  });

  it("persists defaults (debounced) when settings change", async () => {
    vi.useFakeTimers();
    const api = fakeApi();
    const s = new AppStore(api);
    await s.init();
    s.setSize("2K");
    s.setAspect("1:1");
    await vi.advanceTimersByTimeAsync(500);
    expect(api.saveSettings).toHaveBeenCalledTimes(1);
    expect(api.saveSettings).toHaveBeenCalledWith(
      expect.objectContaining({ defaultSize: "2K", defaultAspectRatio: "1:1" }),
    );
    vi.useRealTimers();
  });

  it("delete removes from history", async () => {
    const api = fakeApi({ listHistory: vi.fn().mockResolvedValue([historyItem()]) });
    const s = new AppStore(api);
    await s.init();
    await s.deleteItem(s.history[0], true);
    expect(api.deleteHistory).toHaveBeenCalledWith("h1", true);
    expect(s.history).toHaveLength(0);
  });
});
