import { type QueryStatus, useKeyedQuery } from "../../hooks/useKeyedQuery";
import {
  getPlayerDevelopment,
  type PlayerDevelopment,
} from "../../services/playerDevelopmentService";

export type DevelopmentStatus = QueryStatus;

/** The club's readings of one player, fetched when a profile opens and when the game date moves. */
export function usePlayerDevelopment(
  playerId: string,
  currentDate: string,
): { development: PlayerDevelopment | null; status: DevelopmentStatus } {
  const { data, status } = useKeyedQuery(playerId, currentDate, () =>
    getPlayerDevelopment(playerId),
  );
  return { development: data, status };
}
