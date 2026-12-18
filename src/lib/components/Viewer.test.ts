import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { clearMocks, mockConvertFileSrc, mockIPC } from "@tauri-apps/api/mocks";

const saveDialog = vi.fn();
vi.mock("@tauri-apps/plugin-dialog", () => ({ save: (...a: unknown[]) => saveDialog(...a), open: vi.fn() }));

import Viewer from "./Viewer.svelte";
import { AppStore } from "../state.svelte";
import { fakeApi, historyItem } from "../../tests/fakes";

let calls: [string, unknown][] = [];

beforeEach(() => {
  calls = [];
  mockConvertFileSrc("linux");
  mockIPC((cmd, args) => {
    calls.push([cmd, args]);
    return null;
  });
  saveDialog.mockReset();
});
afterEach(() => clearMocks());

async function setup() {
  const store = new AppStore(fakeApi({ listHistory: vi.fn().mockResolvedValue([historyItem()]) }));
  await store.init();
  render(Viewer, { store });
  return store;
}

describe("Viewer action ribbon", () => {
  it("is hidden without an image", async () => {
    const store = new AppStore(fakeApi());
    await store.init();
    render(Viewer, { store });
    expect(screen.queryByRole("toolbar", { name: "Image actions" })).not.toBeInTheDocument();
  });

  it("copies the full-resolution image via the backend", async () => {
    const store = await setup();
    const toast = vi.spyOn(store, "toast");
    await fireEvent.click(screen.getByRole("button", { name: /copy image/i }));
    await vi.waitFor(() => expect(calls).toContainEqual(["copy_image", { path: "/out/fox.png" }]));
    await vi.waitFor(() => expect(toast).toHaveBeenCalledWith("success", "Image copied (5504×3072)"));
  });

  it("Save as… exports to the chosen path", async () => {
    await setup();
    saveDialog.mockResolvedValue("/home/me/Desktop/fox.jpg");
    await fireEvent.click(screen.getByRole("button", { name: /save as/i }));
    await vi.waitFor(() =>
      expect(calls).toContainEqual(["export_image", { src: "/out/fox.png", dest: "/home/me/Desktop/fox.jpg" }]),
    );
    expect(saveDialog).toHaveBeenCalledWith(expect.objectContaining({ defaultPath: "fox.png" }));
  });

  it("cancelled Save as does nothing", async () => {
    await setup();
    saveDialog.mockResolvedValue(null);
    await fireEvent.click(screen.getByRole("button", { name: /save as/i }));
    await Promise.resolve();
    expect(calls.find(([c]) => c === "export_image")).toBeUndefined();
  });

  it("Ctrl+S and Ctrl+C shortcuts", async () => {
    await setup();
    saveDialog.mockResolvedValue("/tmp/x.png");
    await fireEvent.keyDown(window, { key: "s", ctrlKey: true });
    await fireEvent.keyDown(window, { key: "c", ctrlKey: true });
    await vi.waitFor(() => {
      expect(saveDialog).toHaveBeenCalled();
      expect(calls.map(([c]) => c)).toContain("copy_image");
    });
  });

  it("shows backend errors as a toast", async () => {
    const store = await setup();
    const toast = vi.spyOn(store, "toast");
    clearMocks();
    mockConvertFileSrc("linux");
    mockIPC(() => {
      throw { kind: "other", message: "Clipboard: no display" };
    });
    await fireEvent.click(screen.getByRole("button", { name: /copy image/i }));
    await vi.waitFor(() => expect(toast).toHaveBeenCalledWith("error", "Clipboard: no display"));
  });
});
