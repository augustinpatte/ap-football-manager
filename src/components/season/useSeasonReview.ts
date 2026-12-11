import { useEffect, useState } from "react";
import { getSeasonReview, type SeasonReview } from "../../services/seasonReviewService";

export type SeasonReviewStatus = "loading" | "ready" | "failed";

/** What a review is asked for by: the club (none is the manager's current one) and the season. */
function reviewKey(season: number, clubId: string | null): string {
  return `${clubId ?? ""}|${season}`;
}

/**
 * One review, asked of the backend when the club or the season changes. An answer that arrives
 * after the choice has changed is dropped, and a view never shows another club-season's review.
 */
export function useSeasonReview(
  season: number | null,
  clubId: string | null = null,
): {
  review: SeasonReview | null;
  status: SeasonReviewStatus;
} {
  const [fetched, setFetched] = useState<{
    key: string;
    review: SeasonReview | null;
    failed: boolean;
  } | null>(null);

  useEffect(() => {
    if (season === null) return;
    const key = reviewKey(season, clubId);
    let cancelled = false;
    getSeasonReview(season, clubId)
      .then((review) => {
        if (!cancelled) setFetched({ key, review, failed: false });
      })
      .catch(() => {
        if (!cancelled) setFetched({ key, review: null, failed: true });
      });
    return () => {
      cancelled = true;
    };
  }, [season, clubId]);

  if (season === null || !fetched || fetched.key !== reviewKey(season, clubId)) {
    return { review: null, status: "loading" };
  }
  return { review: fetched.review, status: fetched.failed ? "failed" : "ready" };
}
