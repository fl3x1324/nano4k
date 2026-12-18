import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { api, toAppError } from "./api";

afterEach(() => clearMocks());

describe("api (Tauri IPC)", () => {
  it("passes the generate request under `request`", async () => {
    let seen: { cmd: string; args: unknown } | null = null;
    mockIPC((cmd, args) => {
      seen = { cmd, args };
      return { id: "1" };
    });
    const req = { model: "m", prompt: "p", aspectRatio: "1:1", imageSize: "4K", referencePaths: [], outputFormat: "png" as const };
    await api.generate(req);
    expect(seen).toEqual({ cmd: "generate", args: { request: req } });
  });

  it("uses camelCase arg names for multi-arg commands", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return null;
    });
    await api.deleteHistory("abc", true);
    await api.listHistory(10, 5, "fox");
    expect(calls).toEqual([
      ["delete_history", { id: "abc", deleteFile: true }],
      ["list_history", { limit: 10, offset: 5, query: "fox" }],
    ]);
  });

  it("rejects with a structured AppError", async () => {
    mockIPC(() => {
      throw { kind: "rate_limited", message: "slow down" };
    });
    await expect(api.listModels()).rejects.toEqual({ kind: "rate_limited", message: "slow down" });
  });

  it("toAppError normalizes odd throwables", () => {
    expect(toAppError("boom")).toEqual({ kind: "other", message: "boom" });
    expect(toAppError(new Error("x"))).toEqual({ kind: "other", message: "x" });
    expect(toAppError(42)).toEqual({ kind: "other", message: "42" });
  });
});
