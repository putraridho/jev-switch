import { describe, expect, it } from "vitest";
import { hashParams } from "./hash";

function read(hash: string): Record<string, string> {
  return Object.fromEntries(hashParams(hash));
}

describe("hashParams", () => {
  it("reads the query form", () => {
    expect(read("#view=provider&provider=codex&theme=dark")).toEqual({
      view: "provider",
      provider: "codex",
      theme: "dark",
    });
  });

  it("reads the path form the shell builds", () => {
    expect(read("#/chat")).toEqual({ view: "chat" });
    expect(read("#/provider/claude")).toEqual({
      view: "provider",
      provider: "claude",
    });
    expect(read("#/settings?theme=dark&fixture=mixed")).toEqual({
      view: "settings",
      theme: "dark",
      fixture: "mixed",
    });
    expect(read("#/overview&theme=light")).toEqual({
      view: "overview",
      theme: "light",
    });
  });

  it("lets the query name the view over the path", () => {
    expect(read("#/provider?provider=grok")).toEqual({
      view: "provider",
      provider: "grok",
    });
  });

  it("is empty for no fragment", () => {
    expect(read("")).toEqual({});
    expect(read("#")).toEqual({});
    expect(read("#/")).toEqual({});
  });
});
