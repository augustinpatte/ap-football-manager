import { type QueryStatus, useKeyedQuery } from "../../hooks/useKeyedQuery";
import { getPlayerTimeline, type PlayerTimeline } from "../../services/playerTimelineService";

export type TimelineStatus = QueryStatus;

/** The career timeline of one player, fetched when a profile opens and again when the game date
 * moves (a match or a day can add to it). */
export function usePlayerTimeline(
  playerId: string,
  currentDate: string,
): { timeline: PlayerTimeline | null; status: TimelineStatus } {
  const { data, status } = useKeyedQuery(playerId, currentDate, () => getPlayerTimeline(playerId));
  return { timeline: data, status };
}
