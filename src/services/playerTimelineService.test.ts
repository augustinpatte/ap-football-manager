import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { getPlayerDevelopment } from "./playerDevelopmentService";
import { getPlayerTimeline } from "./playerTimelineService";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

describe("player timeline and development services", () => {
  beforeEach(() => vi.mocked(invoke).mockReset());

  /** Given the backend's answer in its own shape, then it is returned as is. */
  it("returns a well-formed answer", async () => {
    const timeline = {
      playerId: "p",
      trackingSince: "",
      followed: false,
      retired: false,
      movementsKnown: true,
      entries: [],
    };
    vi.mocked(invoke).mockResolvedValue(timeline);
    expect(await getPlayerTimeline("p")).toEqual(timeline);
    expect(invoke).toHaveBeenCalledWith("get_player_timeline", { playerId: "p" });
  });

  /** Given an answer that is not that shape (nothing, or an empty object), then there is no answer. */
  it("turns a malformed answer into no answer", async () => {
    for (const bad of [undefined, null, {}, "x", { entries: "no" }]) {
      vi.mocked(invoke).mockResolvedValue(bad);
      expect(await getPlayerTimeline("p")).toBeNull();
      expect(await getPlayerDevelopment("p")).toBeNull();
    }
  });
});
