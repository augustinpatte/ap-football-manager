import { useEffect, useState } from "react";
import { getPlayerTimeline, type PlayerTimeline } from "../../services/playerTimelineService";

export type TimelineStatus = "loading" | "ready" | "failed";

/**
 * The career timeline of one player, fetched when a profile opens and again when the game date
 * moves (a match or a day can add to it). A timeline fetched for another player is never shown.
 */
export function usePlayerTimeline(
  playerId: string,
  currentDate: string,
): { timeline: PlayerTimeline | null; status: TimelineStatus } {
  const [fetched, setFetched] = useState<{
    playerId: string;
    timeline: PlayerTimeline | null;
    failed: boolean;
  } | null>(null);

  useEffect(() => {
    let cancelled = false;
    getPlayerTimeline(playerId)
      .then((timeline) => {
        if (!cancelled) setFetched({ playerId, timeline, failed: false });
      })
      .catch(() => {
        if (!cancelled) setFetched({ playerId, timeline: null, failed: true });
      });
    return () => {
      cancelled = true;
    };
    // `currentDate` is a refetch trigger, not read inside.
  }, [playerId, currentDate]);

  if (!fetched || fetched.playerId !== playerId) return { timeline: null, status: "loading" };
  return { timeline: fetched.timeline, status: fetched.failed ? "failed" : "ready" };
}
