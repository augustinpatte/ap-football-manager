import { describe, expect, it, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";

import { useDigestAdvance } from "./useDigestAdvance";
import type { OneDayResponse } from "../services/advanceTimeService";
import type { GameStateData } from "../store/gameStore";

vi.mock("../services/advanceTimeService", () => ({
  advanceOneDay: vi.fn(),
}));
vi.mock("../services/sessionService", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../services/sessionService")>()),
  getActiveGame: vi.fn(),
}));
vi.mock("../components/dashboard/advanceRecap", () => ({
  buildAdvanceRecap: vi.fn().mockReturnValue({
    advancedTo: "2026-09-02",
    matches: [],
    transfers: [],
    news: [],
    inbox: [],
    hasEvents: false,
  }),
  detectAttentionEvents: vi.fn().mockReturnValue([]),
}));

const { advanceOneDay } = await import("../services/advanceTimeService");
const { detectAttentionEvents } = await import("../components/dashboard/advanceRecap");
const { getActiveGame } = await import("../services/sessionService");
const { useGameStore } = await import("../store/gameStore");
const mockedGetActiveGame = vi.mocked(getActiveGame);
const mockedAdvanceOneDay = vi.mocked(advanceOneDay);
const mockedDetectAttentionEvents = vi.mocked(detectAttentionEvents);

function makeAdvancedResponse(date: string): OneDayResponse {
  return {
    action: "advanced",
    date,
    results: [],
    game: { clock: { current_date: `${date}T00:00:00Z` } } as never,
  };
}

describe("useDigestAdvance", () => {
  const setGameState = vi.fn();
  const onFired = vi.fn();

  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("starts not running and with empty entries", () => {
    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));
    expect(result.current.isRunning).toBe(false);
    expect(result.current.entries).toEqual([]);
    expect(result.current.stopReason).toBeNull();
    expect(result.current.isVisible).toBe(false);
  });

  it("accumulates entries for each advanced day until match_day stop", async () => {
    mockedAdvanceOneDay
      .mockResolvedValueOnce(makeAdvancedResponse("2026-09-01"))
      .mockResolvedValueOnce(makeAdvancedResponse("2026-09-02"))
      .mockResolvedValueOnce({ action: "match_day", date: "2026-09-03", results: [] });

    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));

    await act(async () => {
      await result.current.startDigest();
    });

    expect(result.current.isRunning).toBe(false);
    expect(result.current.entries).toHaveLength(2);
    expect(result.current.entries[0].date).toBe("2026-09-01");
    expect(result.current.entries[1].date).toBe("2026-09-02");
    expect(result.current.stopReason).toEqual({ kind: "match_day" });
    expect(result.current.isVisible).toBe(true);
  });

  it("stops with blocked reason and surfaces blockers", async () => {
    mockedAdvanceOneDay.mockResolvedValueOnce({
      action: "blocked",
      date: "2026-09-01",
      blockers: [{ id: "injured_xi", severity: "warn", text: "2 injured", tab: "Squad" }],
      results: [],
    });

    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));

    await act(async () => {
      await result.current.startDigest();
    });

    expect(result.current.stopReason).toMatchObject({ kind: "blocked" });
    if (result.current.stopReason?.kind === "blocked") {
      expect(result.current.stopReason.blockers).toHaveLength(1);
    }
    expect(result.current.entries).toHaveLength(0);
  });

  it("calls onFired and sets fired stop reason when manager is dismissed", async () => {
    mockedAdvanceOneDay.mockResolvedValueOnce({
      action: "fired",
      date: "2026-09-01",
      results: [],
      game: { clock: { current_date: "2026-09-02T00:00:00Z" } } as never,
    });

    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));

    await act(async () => {
      await result.current.startDigest();
    });

    expect(onFired).toHaveBeenCalledOnce();
    expect(result.current.stopReason).toEqual({ kind: "fired" });
  });

  it("stops with an event reason when a day produces an attention event", async () => {
    mockedAdvanceOneDay
      .mockResolvedValueOnce(makeAdvancedResponse("2026-09-01"))
      .mockResolvedValueOnce(makeAdvancedResponse("2026-09-02"));
    mockedDetectAttentionEvents.mockReturnValueOnce([]).mockReturnValueOnce(["userTransfer"]);

    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));

    await act(async () => {
      await result.current.startDigest();
    });

    // The loop stops after the eventful day: no third advance call.
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(2);
    expect(result.current.entries).toHaveLength(2);
    expect(result.current.stopReason).toEqual({
      kind: "event",
      events: ["userTransfer"],
    });
    expect(result.current.isRunning).toBe(false);
  });

  it("resuming after an event stop keeps the accumulated feed", async () => {
    mockedAdvanceOneDay.mockResolvedValueOnce(makeAdvancedResponse("2026-09-01"));
    mockedDetectAttentionEvents.mockReturnValueOnce(["highPriorityInbox"]);

    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));

    await act(async () => {
      await result.current.startDigest();
    });
    expect(result.current.entries).toHaveLength(1);

    mockedAdvanceOneDay
      .mockResolvedValueOnce(makeAdvancedResponse("2026-09-02"))
      .mockResolvedValueOnce({ action: "match_day", date: "2026-09-03", results: [] });

    await act(async () => {
      await result.current.startDigest({ resume: true });
    });

    expect(result.current.entries.map((entry) => entry.date)).toEqual(["2026-09-01", "2026-09-02"]);
    expect(result.current.stopReason).toEqual({ kind: "match_day" });
  });

  it("showStaticDigest presents a finished batch advance in the feed", () => {
    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));

    const entry = {
      date: "2026-09-01",
      recap: {
        advancedTo: "2026-09-02",
        matches: [],
        transfers: [],
        news: [],
        inbox: [],
        hasEvents: false,
        userTransferInWindow: false,
        userNewsInWindow: false,
      },
    };

    act(() => {
      result.current.showStaticDigest([entry], { kind: "match_day" });
    });

    expect(result.current.entries).toEqual([entry]);
    expect(result.current.stopReason).toEqual({ kind: "match_day" });
    expect(result.current.isRunning).toBe(false);
    expect(result.current.isVisible).toBe(true);
  });

  it("dismissDigest resets all state", async () => {
    mockedAdvanceOneDay.mockResolvedValueOnce({
      action: "match_day",
      date: "2026-09-01",
      results: [],
    });

    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));

    await act(async () => {
      await result.current.startDigest();
    });

    expect(result.current.stopReason).not.toBeNull();

    act(() => {
      result.current.dismissDigest();
    });

    expect(result.current.entries).toEqual([]);
    expect(result.current.stopReason).toBeNull();
    expect(result.current.isVisible).toBe(false);
  });

  /**
   * Given a run that stopped on a blocker and the manager chose "continue anyway"
   * When the run resumes
   * Then the first day is advanced past the blockers (the backend is told so), and the following
   * days are checked as usual.
   */
  it("passes the manager's 'continue anyway' to the first day only", async () => {
    mockedAdvanceOneDay
      .mockResolvedValueOnce(makeAdvancedResponse("2026-09-01"))
      .mockResolvedValueOnce(makeAdvancedResponse("2026-09-02"))
      .mockResolvedValueOnce({ action: "match_day", date: "2026-09-03", results: [] });

    const { result } = renderHook(() => useDigestAdvance(setGameState, onFired));
    await act(async () => {
      await result.current.startDigest({ resume: true, ignoreBlockers: true });
    });

    expect(mockedAdvanceOneDay.mock.calls.map((call) => call[0] ?? false)).toEqual([
      true,
      false,
      false,
    ]);
  });
});

describe("Stop during an accepted backend day", () => {
  /**
   * Given a day the backend has already played (Stop does not roll it back)
   * When Stop was pressed before the IPC answer arrived
   * Then the committed snapshot is still applied, and the run stops without another day.
   */
  it("applies the committed day even if Stop happened before the IPC result arrived", async () => {
    const apply = vi.fn();
    const fired = vi.fn();
    let resolve!: (value: OneDayResponse) => void;
    mockedAdvanceOneDay.mockReset();
    mockedAdvanceOneDay.mockReturnValueOnce(
      new Promise((r) => {
        resolve = r;
      }),
    );
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    let pending!: Promise<void>;
    act(() => {
      pending = result.current.startDigest();
    });
    act(() => {
      result.current.abortDigest();
    });
    const committed = makeAdvancedResponse("2026-07-05");
    await act(async () => {
      resolve(committed);
      await pending;
    });
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(1);
    expect(result.current.stopReason).toEqual({ kind: "stopped" });
    expect(apply).toHaveBeenCalledWith(committed.game);
  });

  /**
   * Given the committed day is a dismissal
   * When Stop was pressed while it was in flight
   * Then the dismissal still reaches the player.
   */
  it("does not suppress a dismissal committed while Stop is pending", async () => {
    const apply = vi.fn();
    const fired = vi.fn();
    let resolve!: (value: OneDayResponse) => void;
    mockedAdvanceOneDay.mockReset();
    mockedAdvanceOneDay.mockReturnValueOnce(
      new Promise((r) => {
        resolve = r;
      }),
    );
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    let pending!: Promise<void>;
    act(() => {
      pending = result.current.startDigest();
    });
    act(() => {
      result.current.abortDigest();
    });
    const committed = { ...makeAdvancedResponse("2026-07-05"), action: "fired" as const };
    await act(async () => {
      resolve(committed);
      await pending;
    });
    expect(apply).toHaveBeenCalledWith(committed.game);
    expect(fired).toHaveBeenCalledOnce();
  });
});

type Deferred = { promise: Promise<OneDayResponse>; resolve: (value: OneDayResponse) => void };

function deferred(): Deferred {
  let resolve!: (value: OneDayResponse) => void;
  const promise = new Promise<OneDayResponse>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function stampedResponse(
  date: string,
  stamp: { career_token: number; state_revision: number },
  action = "advanced",
): OneDayResponse {
  return {
    action,
    date,
    results: [],
    game: { clock: { current_date: `${date}T00:00:00Z` }, ...stamp } as never,
  };
}

describe("a digest run around Stop, unmount and career changes", () => {
  const apply = vi.fn();
  const fired = vi.fn();

  beforeEach(() => {
    vi.clearAllMocks();
    mockedAdvanceOneDay.mockReset();
    mockedGetActiveGame.mockReset();
    // clearAllMocks keeps queued once-values: a test that never consumed its own would otherwise
    // decide the next one.
    mockedDetectAttentionEvents.mockReset();
    mockedDetectAttentionEvents.mockReturnValue([]);
    useGameStore.setState({ gameState: null, careerEpoch: 0, closedCareerToken: null });
  });

  /**
   * Given Stop was pressed while the first day was in flight
   * When the run reaches its next day boundary
   * Then no further day is dispatched.
   */
  it("sends no second day when Stop is pressed while the first is in flight", async () => {
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    let pending!: Promise<void>;
    const first = deferred();
    mockedAdvanceOneDay.mockReturnValueOnce(first.promise);
    act(() => {
      pending = result.current.startDigest();
    });
    act(() => result.current.abortDigest());
    await act(async () => {
      first.resolve(makeAdvancedResponse("2026-07-05"));
      await pending;
    });
    // The run began, so exactly one day was dispatched, and Stop prevented every later one.
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(1);
  });

  /**
   * Given the stopped day raised an attention event
   * When its answer arrives after Stop
   * Then the player is told about the event, the day is in the feed and applied once.
   */
  it("keeps the attention event of a day accepted while Stop was pending", async () => {
    const first = deferred();
    mockedAdvanceOneDay.mockReturnValueOnce(first.promise);
    mockedDetectAttentionEvents.mockReturnValueOnce(["userTransfer"]);
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    let pending!: Promise<void>;
    act(() => {
      pending = result.current.startDigest();
    });
    act(() => result.current.abortDigest());
    await act(async () => {
      first.resolve(makeAdvancedResponse("2026-07-05"));
      await pending;
    });
    expect(apply).toHaveBeenCalledTimes(1);
    expect(result.current.entries.map((entry) => entry.date)).toEqual(["2026-07-05"]);
    expect(result.current.stopReason).toEqual({ kind: "event", events: ["userTransfer"] });
  });

  /**
   * Given Stop pressed twice and Start pressed while the day is still in flight
   * When the day is answered
   * Then one command was sent and the snapshot applied once.
   */
  it("treats repeated Stop and a second Start as one run", async () => {
    const first = deferred();
    mockedAdvanceOneDay.mockReturnValueOnce(first.promise);
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    let pending!: Promise<void>;
    act(() => {
      pending = result.current.startDigest();
    });
    act(() => result.current.abortDigest());
    act(() => result.current.abortDigest());
    await act(async () => {
      await result.current.startDigest();
    });
    await act(async () => {
      first.resolve(makeAdvancedResponse("2026-07-05"));
      await pending;
    });
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(1);
    expect(apply).toHaveBeenCalledTimes(1);
    expect(result.current.isRunning).toBe(false);
  });

  /**
   * Given the Dashboard was left while a day was in flight
   * When the day is answered
   * Then its snapshot is applied (the backend played it) and no further day is dispatched.
   */
  it("applies the in-flight day after unmount and sends no more", async () => {
    const first = deferred();
    mockedAdvanceOneDay.mockReturnValueOnce(first.promise);
    const { result, unmount } = renderHook(() => useDigestAdvance(apply, fired));
    let pending!: Promise<void>;
    act(() => {
      pending = result.current.startDigest();
    });
    unmount();
    first.resolve(makeAdvancedResponse("2026-07-05"));
    await pending;
    expect(apply).toHaveBeenCalledTimes(1);
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(1);
  });

  /**
   * Given the career was replaced while a day was in flight
   * When the old career's dismissal arrives
   * Then no modal fires in the new career and no further day is sent.
   */
  it("does not fire a dismissal modal in a replacement career", async () => {
    const first = deferred();
    mockedAdvanceOneDay.mockReturnValueOnce(first.promise);
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    let pending!: Promise<void>;
    act(() => {
      pending = result.current.startDigest();
    });
    act(() => useGameStore.getState().setGameActive(true, "Someone Else"));
    await act(async () => {
      first.resolve({ ...makeAdvancedResponse("2026-07-05"), action: "fired" });
      await pending;
    });
    expect(fired).not.toHaveBeenCalled();
    expect(result.current.stopReason).toBeNull();
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(1);
  });

  /**
   * Given a late answer stamped with an older career than the one on screen
   * When it arrives through the real store
   * Then the screen keeps the newer career (the store's fence, not a mock, decides).
   */
  it("leaves a newer career on screen when an older career's day arrives late", async () => {
    const first = deferred();
    mockedAdvanceOneDay.mockReturnValueOnce(first.promise);
    useGameStore.setState({
      gameState: { career_token: 7, state_revision: 3 } as never,
    });
    const realApply = (game: GameStateData) => useGameStore.getState().setGameState(game);
    const { result } = renderHook(() => useDigestAdvance(realApply, fired));
    let pending!: Promise<void>;
    act(() => {
      pending = result.current.startDigest();
    });
    await act(async () => {
      first.resolve(stampedResponse("2026-07-05", { career_token: 6, state_revision: 99 }));
      await pending;
    });
    expect(useGameStore.getState().gameState?.career_token).toBe(7);
  });

  /**
   * Given the backend answers match_day with a newer revision than the one shown
   * When the run stops
   * Then the newer snapshot is shown; an unchanged one is not re-applied as an edit.
   */
  it("shows a newer snapshot on match_day and ignores an unchanged one", async () => {
    useGameStore.setState({ gameState: { career_token: 1, state_revision: 4 } as never });
    mockedAdvanceOneDay.mockResolvedValueOnce(
      stampedResponse("2026-07-05", { career_token: 1, state_revision: 4 }, "match_day"),
    );
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    await act(async () => {
      await result.current.startDigest();
    });
    expect(apply).not.toHaveBeenCalled();

    mockedAdvanceOneDay.mockResolvedValueOnce(
      stampedResponse("2026-07-05", { career_token: 1, state_revision: 5 }, "blocked"),
    );
    await act(async () => {
      await result.current.startDigest();
    });
    expect(apply).toHaveBeenCalledTimes(1);
    expect(result.current.stopReason).toMatchObject({ kind: "blocked" });
  });

  /**
   * Given a played day answered with no game (a broken command contract)
   * When the run reads it
   * Then it stops with an error and refreshes from the backend, instead of asking for more days.
   */
  it("stops with an error and refreshes on a played day with no snapshot", async () => {
    mockedAdvanceOneDay.mockResolvedValue({ action: "advanced", date: "2026-07-05", results: [] });
    const refreshed = { career_token: 1, state_revision: 9 } as never;
    mockedGetActiveGame.mockResolvedValueOnce(refreshed);
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    await act(async () => {
      await result.current.startDigest();
    });
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(1);
    expect(apply).toHaveBeenCalledWith(refreshed);
    expect(result.current.stopReason).toEqual({ kind: "error" });
  });

  /**
   * Given an action this client does not know
   * Then the run stops with an error rather than looping.
   */
  it("stops with an error on an unknown action", async () => {
    mockedAdvanceOneDay.mockResolvedValue({
      action: "teleported",
      date: "2026-07-05",
      game: { career_token: 1, state_revision: 1 } as never,
    });
    mockedGetActiveGame.mockRejectedValueOnce(new Error("no session"));
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    await act(async () => {
      await result.current.startDigest();
    });
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(1);
    expect(result.current.stopReason).toEqual({ kind: "error" });
  });

  /**
   * Given a command that rejects (a day may or may not have been played)
   * Then the screen is refreshed from the backend and the run reports an error.
   */
  it("refreshes the screen after a rejected command", async () => {
    mockedAdvanceOneDay.mockRejectedValueOnce(new Error("ipc down"));
    const refreshed = { career_token: 1, state_revision: 2 } as never;
    mockedGetActiveGame.mockResolvedValueOnce(refreshed);
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    await act(async () => {
      await result.current.startDigest();
    });
    expect(apply).toHaveBeenCalledWith(refreshed);
    expect(result.current.stopReason).toEqual({ kind: "error" });
  });

  /**
   * Given the backend reports the user's season over,
   * When the run asks for another day,
   * Then it stops there ("season_complete") and asks for nothing more.
   */
  it("stops on a completed season without asking for another day", async () => {
    mockedAdvanceOneDay.mockResolvedValue(
      stampedResponse("2026-05-30", { career_token: 1, state_revision: 1 }, "season_complete"),
    );
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    await act(async () => {
      await result.current.startDigest();
    });
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(1);
    expect(result.current.stopReason).toEqual({ kind: "season_complete" });
  });

  /**
   * Given sixty quiet days in a row,
   * When the run has used its days,
   * Then it says so (with the count) instead of ending with nothing to read.
   */
  it("reports the day limit when sixty days pass with nothing to stop for", async () => {
    mockedAdvanceOneDay.mockImplementation(async () => makeAdvancedResponse("2026-09-01"));
    const { result } = renderHook(() => useDigestAdvance(apply, fired));
    await act(async () => {
      await result.current.startDigest();
    });
    expect(mockedAdvanceOneDay).toHaveBeenCalledTimes(60);
    expect(result.current.stopReason).toEqual({ kind: "day_limit", days: 60 });
  });
});
