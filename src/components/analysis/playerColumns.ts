import type { PlayerRow, PlayerSortKey } from "../../services/analysisService";

export interface PlayerColumn {
  key: string;
  /** The order the header asks for; a column without one is not sortable. */
  sort?: PlayerSortKey;
  value: (row: PlayerRow) => number | null;
}

export const PLAYER_COLUMNS: PlayerColumn[] = [
  { key: "appearances", sort: "appearances", value: (r) => r.appearances },
  { key: "minutes", sort: "minutes", value: (r) => r.minutes },
  { key: "goals", sort: "goals", value: (r) => r.goals },
  { key: "assists", sort: "assists", value: (r) => r.assists },
  { key: "contributions", sort: "contributions", value: (r) => r.goals + r.assists },
  { key: "rating", sort: "rating", value: (r) => r.averageRating },
  { key: "ratedMatches", value: (r) => r.ratedMatches },
  { key: "goalsPer90", sort: "goalsPer90", value: (r) => r.goalsPer90 },
  { key: "assistsPer90", sort: "assistsPer90", value: (r) => r.assistsPer90 },
  { key: "detailMinutes", value: (r) => r.detailMinutes },
  { key: "shots", sort: "shots", value: (r) => r.shots },
  { key: "shotsPer90", value: (r) => r.shotsPer90 },
  { key: "passAccuracy", sort: "passAccuracy", value: (r) => r.passAccuracy },
  { key: "tackles", sort: "tackles", value: (r) => r.tacklesWon },
  { key: "tacklesPer90", value: (r) => r.tacklesPer90 },
  { key: "interceptions", sort: "interceptions", value: (r) => r.interceptions },
  { key: "interceptionsPer90", value: (r) => r.interceptionsPer90 },
  { key: "cleanSheets", value: (r) => r.cleanSheets },
];
