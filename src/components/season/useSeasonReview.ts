import { type QueryStatus, useKeyedQuery } from "../../hooks/useKeyedQuery";
import { getSeasonReview, type SeasonReview } from "../../services/seasonReviewService";

export type SeasonReviewStatus = QueryStatus;

/** What a review is asked for by: the club (none is the manager's current one) and the season. */
function reviewKey(season: number, clubId: string | null): string {
  return `${clubId ?? ""}|${season}`;
}

/** One review, asked of the backend when the club or the season changes. */
export function useSeasonReview(
  season: number | null,
  clubId: string | null = null,
): {
  review: SeasonReview | null;
  status: SeasonReviewStatus;
} {
  const key = season === null ? null : reviewKey(season, clubId);
  const { data, status } = useKeyedQuery(key, "", () => getSeasonReview(season ?? 0, clubId));
  return { review: data, status };
}
