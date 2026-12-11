import { useEffect, useState } from "react";
import {
  getPlayerDevelopment,
  type PlayerDevelopment,
} from "../../services/playerDevelopmentService";

export type DevelopmentStatus = "loading" | "ready" | "failed";

/** The club's readings of one player, fetched when a profile opens and when the game date moves. */
export function usePlayerDevelopment(
  playerId: string,
  currentDate: string,
): { development: PlayerDevelopment | null; status: DevelopmentStatus } {
  const [fetched, setFetched] = useState<{
    playerId: string;
    development: PlayerDevelopment | null;
    failed: boolean;
  } | null>(null);

  useEffect(() => {
    let cancelled = false;
    getPlayerDevelopment(playerId)
      .then((development) => {
        if (!cancelled) setFetched({ playerId, development, failed: false });
      })
      .catch(() => {
        if (!cancelled) setFetched({ playerId, development: null, failed: true });
      });
    return () => {
      cancelled = true;
    };
    // `currentDate` is a refetch trigger, not read inside.
  }, [playerId, currentDate]);

  if (!fetched || fetched.playerId !== playerId) return { development: null, status: "loading" };
  return { development: fetched.development, status: fetched.failed ? "failed" : "ready" };
}
