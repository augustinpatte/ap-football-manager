import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  type AnalysisQuery,
  getTeamAnalysis,
  type TeamAnalysis,
} from "../../services/teamAnalysisService";
import { queryKey, useTeamAnalysis } from "./useTeamAnalysis";

vi.mock("../../services/teamAnalysisService", () => ({ getTeamAnalysis: vi.fn() }));

const answerFor = (season: number) => ({ teamId: "t", season }) as unknown as TeamAnalysis;
const ask = (over: Partial<AnalysisQuery> = {}): AnalysisQuery => ({
  teamId: "t",
  competition: "league",
  venue: "any",
  ...over,
});

function deferred() {
  let resolve!: (value: TeamAnalysis | null) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<TeamAnalysis | null>((ok, no) => {
    resolve = ok;
    reject = no;
  });
  return { promise, resolve, reject };
}

describe("useTeamAnalysis", () => {
  beforeEach(() => {
    vi.mocked(getTeamAnalysis).mockReset();
  });

  /** Given the same question built with its parts in another order, then it is one question. */
  it("keys on the question, not on how it was written", () => {
    expect(queryKey({ ...ask(), last: 5 })).toBe(queryKey({ last: 5, ...ask() }));
    // Every part of the question changes the key, so choosing it asks again.
    for (const part of [
      { venue: "home" },
      { season: 2025 },
      { competitionId: "C2" },
      { benchmark: "worldwide" },
      { last: 5 },
      { competition: "cup" },
      { teamId: "u" },
    ] as Partial<AnalysisQuery>[]) {
      expect(queryKey(ask(part)), JSON.stringify(part)).not.toBe(queryKey(ask()));
    }
  });

  /** Given a question and then another before the first answers, when the first answers last,
   *  then its answer never paints the second question. */
  it("drops an answer to a question that is no longer asked", async () => {
    const first = deferred();
    const second = deferred();
    vi.mocked(getTeamAnalysis)
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result, rerender } = renderHook(({ q }) => useTeamAnalysis(q, "2026-08-01"), {
      initialProps: { q: ask({ venue: "home" }) },
    });
    rerender({ q: ask({ venue: "away" }) });
    expect(result.current.status).toBe("loading");
    await act(async () => second.resolve(answerFor(2)));
    await waitFor(() => expect(result.current.analysis?.season).toBe(2));
    await act(async () => first.resolve(answerFor(1)));
    expect(result.current.analysis?.season).toBe(2);
  });

  /** Given a failure of a superseded question arriving late, then the current one is not failed. */
  it("ignores a late failure of an earlier question", async () => {
    const first = deferred();
    const second = deferred();
    vi.mocked(getTeamAnalysis)
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result, rerender } = renderHook(({ q }) => useTeamAnalysis(q, "2026-08-01"), {
      initialProps: { q: ask({ last: 5 }) },
    });
    rerender({ q: ask({ last: 10 }) });
    await act(async () => second.resolve(answerFor(7)));
    await act(async () => first.reject(new Error("late")));
    expect(result.current.status).toBe("ready");
    expect(result.current.analysis?.season).toBe(7);
  });

  /** Given the game date moving, then the same question is asked again. */
  it("asks again when the game date moves", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(answerFor(1));
    const { rerender } = renderHook(({ date }) => useTeamAnalysis(ask(), date), {
      initialProps: { date: "2026-08-01" },
    });
    await waitFor(() => expect(getTeamAnalysis).toHaveBeenCalledTimes(1));
    rerender({ date: "2026-08-02" });
    await waitFor(() => expect(getTeamAnalysis).toHaveBeenCalledTimes(2));
  });

  /** Given a failing backend, then the failure is reported. */
  it("reports a failure", async () => {
    vi.mocked(getTeamAnalysis).mockRejectedValue(new Error("boom"));
    const { result } = renderHook(() => useTeamAnalysis(ask(), "2026-08-01"));
    await waitFor(() => expect(result.current.status).toBe("failed"));
  });
});
