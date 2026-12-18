import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { mockConvertFileSrc } from "@tauri-apps/api/mocks";
import ControlPanel from "./ControlPanel.svelte";
import { AppStore } from "../state.svelte";
import { fakeApi } from "../../tests/fakes";

mockConvertFileSrc("linux");

async function setup(over = {}) {
  const api = fakeApi(over);
  const store = new AppStore(api);
  await store.init();
  render(ControlPanel, { store });
  return { api, store };
}

describe("ControlPanel", () => {
  it("disables generate until there is a prompt", async () => {
    await setup();
    const btn = screen.getByRole("button", { name: /generate 4k/i });
    expect(btn).toBeDisabled();
    await fireEvent.input(screen.getByLabelText("Prompt"), { target: { value: "a cat" } });
    expect(btn).toBeEnabled();
  });

  it("Ctrl+Enter in the prompt triggers generation", async () => {
    const { api } = await setup();
    const ta = screen.getByLabelText("Prompt");
    await fireEvent.input(ta, { target: { value: "a cat" } });
    await fireEvent.keyDown(ta, { key: "Enter", ctrlKey: true });
    expect(api.generate).toHaveBeenCalledOnce();
  });

  it("shows model sizes and the price estimate", async () => {
    const { store } = await setup();
    const group = screen.getByRole("radiogroup", { name: "Resolution" });
    expect(group.querySelectorAll("button")).toHaveLength(3);
    expect(screen.getByText(/Est\. \$0\.24/)).toBeInTheDocument();
    store.setModel("gemini-3.1-flash-image");
    await Promise.resolve();
    expect(await screen.findByRole("radio", { name: "0.5K" })).toBeInTheDocument();
  });

  it("clicking a size updates the store", async () => {
    const { store } = await setup();
    await fireEvent.click(screen.getByRole("radio", { name: "2K" }));
    expect(store.size).toBe("2K");
    expect(screen.getByRole("button", { name: /generate 2k/i })).toBeInTheDocument();
  });

  it("hides resolution for models without size support", async () => {
    const { store } = await setup();
    store.setModel("gemini-2.5-flash-image");
    await Promise.resolve();
    await vi.waitFor(() =>
      expect(screen.queryByRole("radiogroup", { name: "Resolution" })).not.toBeInTheDocument(),
    );
  });

  it("renders errors from the last generation", async () => {
    const { store } = await setup({
      generate: vi.fn().mockRejectedValue({ kind: "blocked", message: "Blocked: prompt blocked (SAFETY)" }),
    });
    store.prompt = "x";
    await store.generate();
    expect(await screen.findByRole("alert")).toHaveTextContent("SAFETY");
  });
});
