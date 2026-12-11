import { renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { getPlayerTimeline, type PlayerTimeline } from "../../services/playerTimelineService";
import { usePlayerTimeline } from "./usePlayerTimeline";

vi.mock("../../services/playerTimelineService", () => ({
  getPlayerTimeline: vi.fn(),
}));

const timelineOf = (playerId: string): PlayerTimeline => ({
  playerId,
  trackingSince: "2026-08-01",
  followed: true,
  retired: false,
  movementsKnown: true,
  entries: [],
});

describe("usePlayerTimeline", () => {
  beforeEach(() => {
    vi.mocked(getPlayerTimeline).mockReset();
  });

  /** Given a profile that opens, then it is loading and then shows the timeline asked of the backend. */
  it("loads the timeline when a profile opens", async () => {
    vi.mocked(getPlayerTimeline).mockResolvedValue(timelineOf("a"));
    const { result } = renderHook(() => usePlayerTimeline("a", "2026-08-01"));
    expect(result.current.status).toBe("loading");
    await waitFor(() => expect(result.current.status).toBe("ready"));
    expect(result.current.timeline?.playerId).toBe("a");
    expect(getPlayerTimeline).toHaveBeenCalledWith("a");
  });

  /** Given player A shown and the mounted profile handed player B, then not even one render shows A's timeline for B. */
  it("never shows another player's timeline", async () => {
    vi.mocked(getPlayerTimeline).mockResolvedValue(timelineOf("a"));
    const { result, rerender } = renderHook(({ id }) => usePlayerTimeline(id, "2026-08-01"), {
      initialProps: { id: "a" },
    });
    await waitFor(() => expect(result.current.timeline?.playerId).toBe("a"));
    vi.mocked(getPlayerTimeline).mockReturnValue(new Promise(() => {}));
    rerender({ id: "b" });
    expect(result.current.timeline).toBeNull();
    expect(result.current.status).toBe("loading");
  });

  /** Given the game date moving, then the timeline is asked for again (a match may have added to it). */
  it("refetches when the game date moves", async () => {
    vi.mocked(getPlayerTimeline).mockResolvedValue(timelineOf("a"));
    const { rerender } = renderHook(({ date }) => usePlayerTimeline("a", date), {
      initialProps: { date: "2026-08-01" },
    });
    await waitFor(() => expect(getPlayerTimeline).toHaveBeenCalledTimes(1));
    rerender({ date: "2026-08-02" });
    await waitFor(() => expect(getPlayerTimeline).toHaveBeenCalledTimes(2));
  });

  /** Given a failing backend, then the failure is reported, not hidden. */
  it("reports a failure", async () => {
    vi.mocked(getPlayerTimeline).mockRejectedValue(new Error("boom"));
    const { result } = renderHook(() => usePlayerTimeline("a", "2026-08-01"));
    await waitFor(() => expect(result.current.status).toBe("failed"));
  });

  /** Given player A asked for and then B, when A answers after B, then A's timeline never replaces B's. */
  it("drops a late answer for a player who is no longer shown", async () => {
    let resolveA!: (value: PlayerTimeline | null) => void;
    const slowA = new Promise<PlayerTimeline | null>((ok) => {
      resolveA = ok;
    });
    vi.mocked(getPlayerTimeline).mockReturnValueOnce(slowA).mockResolvedValueOnce(timelineOf("b"));
    const { result, rerender } = renderHook(({ id }) => usePlayerTimeline(id, "2026-08-01"), {
      initialProps: { id: "a" },
    });
    rerender({ id: "b" });
    await waitFor(() => expect(result.current.timeline?.playerId).toBe("b"));
    resolveA(timelineOf("a"));
    await Promise.resolve();
    expect(result.current.timeline?.playerId).toBe("b");
  });
});
