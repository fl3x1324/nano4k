import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import TitleBar from "./TitleBar.svelte";

let cmds: string[] = [];

beforeEach(() => {
  cmds = [];
  mockWindows("main");
  mockIPC(
    (cmd) => {
      cmds.push(cmd);
      if (cmd === "plugin:window|is_maximized") return false;
      return null;
    },
    { shouldMockEvents: true },
  );
});
afterEach(() => {
  cleanup(); // unmount (and unlisten) before the mocks disappear
  clearMocks();
});

describe("TitleBar", () => {
  it("window buttons call the window API", async () => {
    render(TitleBar, { onsettings: () => {} });
    await fireEvent.click(screen.getByRole("button", { name: "Minimize" }));
    await fireEvent.click(screen.getByRole("button", { name: "Maximize" }));
    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    await vi.waitFor(() =>
      expect(cmds).toEqual(
        expect.arrayContaining(["plugin:window|minimize", "plugin:window|toggle_maximize", "plugin:window|close"]),
      ),
    );
  });

  it("settings button opens settings and shows the missing-key dot", async () => {
    const onsettings = vi.fn();
    const { container } = render(TitleBar, { onsettings, needsKey: true });
    await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(onsettings).toHaveBeenCalledOnce();
    expect(container.querySelector(".bg-rose")).not.toBeNull();
  });

  it("has a drag region", () => {
    const { container } = render(TitleBar, { onsettings: () => {} });
    expect(container.querySelector("header[data-tauri-drag-region]")).not.toBeNull();
  });
});
