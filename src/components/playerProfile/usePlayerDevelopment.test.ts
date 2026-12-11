import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  getPlayerDevelopment,
  type PlayerDevelopment,
} from "../../services/playerDevelopmentService";
import { usePlayerDevelopment } from "./usePlayerDevelopment";

vi.mock("../../services/playerDevelopmentService", () => ({
  getPlayerDevelopment: vi.fn(),
}));

const developmentOf = (playerId: string): PlayerDevelopment => ({
  playerId,
  trackingSince: "2026-08-15",
  ownedNow: true,
  retired: false,
  samples: [],
});

function deferred() {
  let resolve!: (value: PlayerDevelopment | null) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<PlayerDevelopment | null>((ok, no) => {
    resolve = ok;
    reject = no;
  });
  return { promise, resolve, reject };
}

describe("usePlayerDevelopment", () => {
  beforeEach(() => {
    vi.mocked(getPlayerDevelopment).mockReset();
  });

  /** Given a profile that opens, then it is loading and then shows what the backend answered. */
  it("loads the readings when a profile opens", async () => {
    vi.mocked(getPlayerDevelopment).mockResolvedValue(developmentOf("a"));
    const { result } = renderHook(() => usePlayerDevelopment("a", "2026-08-15"));
    expect(result.current.status).toBe("loading");
    await waitFor(() => expect(result.current.status).toBe("ready"));
    expect(result.current.development?.playerId).toBe("a");
  });

  /** Given player A asked for and then player B before A answers, when A answers last, then A's
   *  readings never paint B's profile, not even for one render. */
  it("drops the answer for a player who is no longer shown", async () => {
    const first = deferred();
    const second = deferred();
    vi.mocked(getPlayerDevelopment)
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result, rerender } = renderHook(({ id }) => usePlayerDevelopment(id, "2026-08-15"), {
      initialProps: { id: "a" },
    });
    rerender({ id: "b" });
    expect(result.current.development).toBeNull();
    await act(async () => second.resolve(developmentOf("b")));
    await waitFor(() => expect(result.current.development?.playerId).toBe("b"));
    await act(async () => first.resolve(developmentOf("a")));
    expect(result.current.development?.playerId).toBe("b");
  });

  /** Given a failure of the superseded request arriving late, then the current one is not marked failed. */
  it("ignores a late failure of an earlier player's request", async () => {
    const first = deferred();
    const second = deferred();
    vi.mocked(getPlayerDevelopment)
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result, rerender } = renderHook(({ id }) => usePlayerDevelopment(id, "2026-08-15"), {
      initialProps: { id: "a" },
    });
    rerender({ id: "b" });
    await act(async () => second.resolve(developmentOf("b")));
    await act(async () => first.reject(new Error("late")));
    expect(result.current.status).toBe("ready");
    expect(result.current.development?.playerId).toBe("b");
  });

  /** Given the game date moving, then the readings are asked for again (a month may have added one). */
  it("refetches when the game date moves", async () => {
    vi.mocked(getPlayerDevelopment).mockResolvedValue(developmentOf("a"));
    const { rerender } = renderHook(({ date }) => usePlayerDevelopment("a", date), {
      initialProps: { date: "2026-08-15" },
    });
    await waitFor(() => expect(getPlayerDevelopment).toHaveBeenCalledTimes(1));
    rerender({ date: "2026-09-01" });
    await waitFor(() => expect(getPlayerDevelopment).toHaveBeenCalledTimes(2));
  });

  /** Given the game date moving, then the readings are asked for again (a month may have added one). */
  it("refetches when the game date moves", async () => {
    vi.mocked(getPlayerDevelopment).mockResolvedValue(developmentOf("a"));
    const { rerender } = renderHook(({ date }) => usePlayerDevelopment("a", date), {
      initialProps: { date: "2026-08-15" },
    });
    await waitFor(() => expect(getPlayerDevelopment).toHaveBeenCalledTimes(1));
    rerender({ date: "2026-09-01" });
    await waitFor(() => expect(getPlayerDevelopment).toHaveBeenCalledTimes(2));
  });

  /** Given a failing backend, then the failure is reported, not hidden. */
  it("reports a failure", async () => {
    vi.mocked(getPlayerDevelopment).mockRejectedValue(new Error("boom"));
    const { result } = renderHook(() => usePlayerDevelopment("a", "2026-08-15"));
    await waitFor(() => expect(result.current.status).toBe("failed"));
    expect(result.current.development).toBeNull();
  });
});
