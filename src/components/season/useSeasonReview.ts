import { useEffect, useState } from "react";
import { getSeasonReview, type SeasonReview } from "../../services/seasonReviewService";

export type SeasonReviewStatus = "loading" | "ready" | "failed";

/** One season's review, asked of the backend when the season changes. Never shows another season's. */
export function useSeasonReview(season: number | null): {
  review: SeasonReview | null;
  status: SeasonReviewStatus;
} {
  const [fetched, setFetched] = useState<{
    season: number;
    review: SeasonReview | null;
    failed: boolean;
  } | null>(null);

  useEffect(() => {
    if (season === null) return;
    let cancelled = false;
    getSeasonReview(season)
      .then((review) => {
        if (!cancelled) setFetched({ season, review, failed: false });
      })
      .catch(() => {
        if (!cancelled) setFetched({ season, review: null, failed: true });
      });
    return () => {
      cancelled = true;
    };
  }, [season]);

  if (season === null || !fetched || fetched.season !== season) {
    return { review: null, status: "loading" };
  }
  return { review: fetched.review, status: fetched.failed ? "failed" : "ready" };
}
