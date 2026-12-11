import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { getSeasonReview, type SeasonReview } from "../../services/seasonReviewService";
import { useSeasonReview } from "./useSeasonReview";

vi.mock("../../services/seasonReviewService", () => ({ getSeasonReview: vi.fn() }));

const reviewOf = (clubId: string, season: number) =>
  ({ clubId, season, milestones: [] }) as unknown as SeasonReview;

function deferred() {
  let resolve!: (review: SeasonReview | null) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<SeasonReview | null>((ok, no) => {
    resolve = ok;
    reject = no;
  });
  return { promise, resolve, reject };
}

describe("useSeasonReview", () => {
  beforeEach(() => {
    vi.mocked(getSeasonReview).mockReset();
  });

  /** Given a season asked for and then another before the first answers, when the first answers
   *  last, then it is dropped: the view only ever shows the review it asked for. */
  it("drops an answer that arrives after the season changed", async () => {
    const first = deferred();
    const second = deferred();
    vi.mocked(getSeasonReview)
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result, rerender } = renderHook(({ season }) => useSeasonReview(season, "bay"), {
      initialProps: { season: 2026 },
    });
    rerender({ season: 2027 });
    await act(async () => second.resolve(reviewOf("bay", 2027)));
    await waitFor(() => expect(result.current.review?.season).toBe(2027));
    await act(async () => first.resolve(reviewOf("bay", 2026)));
    expect(result.current.review?.season).toBe(2027);
  });

  /** Given the same season at one club and then at another, then the second club's answer replaces
   *  the first and the first club's late answer cannot paint over it. */
  it("keys on the club as well as the season", async () => {
    const bayern = deferred();
    const lincoln = deferred();
    vi.mocked(getSeasonReview)
      .mockReturnValueOnce(bayern.promise)
      .mockReturnValueOnce(lincoln.promise);
    const { result, rerender } = renderHook(({ club }) => useSeasonReview(2027, club), {
      initialProps: { club: "bay" },
    });
    rerender({ club: "lin" });
    expect(result.current.status).toBe("loading");
    await act(async () => lincoln.resolve(reviewOf("lin", 2027)));
    await act(async () => bayern.resolve(reviewOf("bay", 2027)));
    expect(result.current.review?.clubId).toBe("lin");
  });

  /** Given a failure for the old choice that arrives late, then it does not mark the new one failed. */
  it("ignores a late failure of a superseded request", async () => {
    const old = deferred();
    const current = deferred();
    vi.mocked(getSeasonReview)
      .mockReturnValueOnce(old.promise)
      .mockReturnValueOnce(current.promise);
    const { result, rerender } = renderHook(({ season }) => useSeasonReview(season), {
      initialProps: { season: 2026 },
    });
    rerender({ season: 2027 });
    await act(async () => current.resolve(reviewOf("bay", 2027)));
    await act(async () => old.reject(new Error("late")));
    expect(result.current.status).toBe("ready");
    expect(result.current.review?.season).toBe(2027);
  });
});
