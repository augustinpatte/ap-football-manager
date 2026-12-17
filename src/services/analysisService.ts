import { invoke } from "@tauri-apps/api/core";

import type { RatingView } from "./playerRatingService";
import type {
  Cohort,
  CompetitionScope,
  NoStanding,
  Outcome,
  Rank,
  Summary,
} from "./teamAnalysisService";

export type PositionGroup = "goalkeeper" | "defender" | "midfielder" | "forward";
export type Population = "team" | "competition";
export type PlayerSortKey =
  | "name"
  | "contributions"
  | "goals"
  | "assists"
  | "minutes"
  | "appearances"
  | "rating"
  | "goalsPer90"
  | "assistsPer90"
  | "shots"
  | "passAccuracy"
  | "tackles"
  | "interceptions";

export interface PlayerStatsQuery {
  teamId: string;
  population: Population;
  season?: number;
  competition: CompetitionScope;
  competitionId?: string;
  position?: PositionGroup;
  minMinutes: number;
  search: string;
  sort: PlayerSortKey;
  ascending: boolean;
  offset: number;
  limit: number;
}

export interface Percentile {
  metric: string;
  value: number;
  /** Share of the peers below, 0 to 100. */
  percentile: number;
  peers: number;
}

/** How a pass was counted: the classic engine's chain log, the managed engine's every pass, or a
 * match from before provenance was recorded. Counts of different definitions are never added. */
export type PassFamilyName = "chain" | "spatial" | "unknown";

export interface PassFigures {
  family: PassFamilyName;
  minutes: number;
  completed: number;
  attempted: number;
  accuracy: number | null;
}

export interface PlayerRow {
  playerId: string;
  /** Empty when the game no longer holds him. */
  name: string;
  position: PositionGroup | null;
  retired: boolean;
  teamIds: string[];
  appearances: number;
  minutes: number;
  ratedMatches: number;
  averageRating: number | null;
  goals: number;
  assists: number;
  /** Minutes in measured matches; the shot and interception figures are over these. */
  detailMinutes: number;
  /** Minutes of matches in which his side recorded tackles. */
  tackleMinutes: number;
  shots: number | null;
  shotsOnTarget: number | null;
  passesCompleted: number | null;
  passesAttempted: number | null;
  passAccuracy: number | null;
  /** The one definition the pass figures follow (`chain`, `spatial`, `unknown`); null when the
   * selection mixes definitions (no pooled figure is given) or has no recorded passes. */
  passFamily: PassFamilyName | null;
  /** The passes by definition, one entry per family present, with the minutes they cover. */
  passSplit: PassFigures[];
  tacklesWon: number | null;
  interceptions: number | null;
  foulsCommitted: number | null;
  goalsPer90: number | null;
  assistsPer90: number | null;
  shotsPer90: number | null;
  tacklesPer90: number | null;
  interceptionsPer90: number | null;
  shotsOnTargetPer90: number | null;
  foulsPer90: number | null;
  cleanSheets: number | null;
  recentRatings: number[];
  percentiles: Percentile[];
}

export interface PlayerStatistics {
  season: number;
  seasonsAvailable: number[];
  rows: PlayerRow[];
  total: number;
  matches: number;
  measuredMatches: number;
  cohort: Cohort | null;
  noCohort: NoStanding | null;
  per90MinMinutes: number;
  percentileMinMinutes: number;
}

export interface UpcomingFixture {
  fixtureId: string;
  date: string;
  competitionId: string;
  homeTeamId: string;
  awayTeamId: string;
  /** Played on neither club's ground. */
  neutral: boolean;
}

export interface FormMatch {
  fixtureId: string;
  date: string;
  competitionId: string | null;
  home: boolean;
  opponentId: string;
  goalsFor: number;
  goalsAgainst: number;
  outcome: Outcome;
}

export type InsightKind = "observation" | "interpretation" | "suggestion";

export interface Insight {
  kind: InsightKind;
  key: string;
  params: Record<string, string>;
  /** Matches the figures are over. */
  sample: number | null;
}

export interface OpponentReport {
  teamId: string;
  fixture: UpcomingFixture | null;
  asOf: string;
  form: FormMatch[];
  season: Summary;
  home: Summary;
  away: Summary;
  league: { competitionId: string; position: number; played: number; points: number } | null;
  formation: string;
  playStyle: string;
  ranks: Rank[];
  strengths: string[];
  weaknesses: string[];
  lateGoalsFor: number;
  lateGoalsAgainst: number;
  timelines: number;
  dangers: { player: PlayerRow; injured: boolean }[];
  suggestions: Insight[];
}

export interface SideFigures {
  teamId: string;
  teamName: string;
  goals: number;
  penalties: number | null;
  shots: number | null;
  shotsOnTarget: number | null;
  possession: number | null;
  passesCompleted: number | null;
  passesAttempted: number | null;
  /** How the engine counted a pass: `chain` (classic log of the moves of a chain) or `spatial`. */
  passDefinition?: "chain" | "spatial" | null;
  tacklesWon: number | null;
  interceptions: number | null;
  fouls: number | null;
  corners: number | null;
  yellowCards: number | null;
  redCards: number | null;
  usualMatches: number;
  usualShots: number | null;
  usualConversion: number | null;
}

export interface Moment {
  minute: number;
  event: string;
  home: boolean;
  playerId: string | null;
  playerName: string;
  otherPlayerId: string | null;
  otherName: string;
  ownGoal: boolean;
}

export interface Mark {
  playerId: string;
  name: string;
  home: boolean;
  rating: number;
  goals: number;
}

export interface MatchReview {
  fixtureId: string;
  date: string;
  competitionId: string;
  /** The kind of match: a friendly belongs to no competition of the world. */
  competition: string;
  extraTime: boolean;
  home: SideFigures;
  away: SideFigures;
  managerHome: boolean | null;
  measured: boolean;
  timeline: "full" | "goalsOnly" | "none";
  moments: Moment[];
  marks: Mark[];
  insights: Insight[];
}

export type Familiarity = "own" | "known" | "scouted" | "unknown";

export interface Range {
  low: number;
  high: number;
}

export interface ComparedPlayer {
  playerId: string;
  name: string;
  retired: boolean;
  age: number | null;
  position: string;
  alternatePositions: string[];
  teamId: string | null;
  familiarity: Familiarity;
  rating: RatingView | null;
  report: {
    ability: Range;
    potential: Range | null;
    confidence: string;
    scoutedOn: string;
    reports: number;
  } | null;
  attributes: {
    values: Record<string, number>;
    source: "own" | "scout";
    scoutedOn: string | null;
    outOfDate: boolean;
  } | null;
  assessedCeiling: [number, number] | null;
  marketValue: number | null;
  weeklyWage: number | null;
  contractEnd: string | null;
  injured: boolean;
  season: PlayerRow | null;
  readings: { date: string; ovr: number }[];
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null;

export async function getPlayerStatistics(
  query: PlayerStatsQuery,
): Promise<PlayerStatistics | null> {
  const answer = await invoke<unknown>("get_player_statistics", { query });
  return isObject(answer) && Array.isArray(answer.rows)
    ? (answer as unknown as PlayerStatistics)
    : null;
}

/** What is known of a club before a match; without one, of the manager's next opponent. */
export async function getOpponentReport(teamId?: string): Promise<OpponentReport | null> {
  const answer = await invoke<unknown>("get_opponent_report", { teamId: teamId ?? null });
  return isObject(answer) && Array.isArray(answer.form)
    ? (answer as unknown as OpponentReport)
    : null;
}

export async function getMatchAnalysis(fixtureId: string): Promise<MatchReview | null> {
  const answer = await invoke<unknown>("get_match_analysis", { fixtureId });
  return isObject(answer) && Array.isArray(answer.insights)
    ? (answer as unknown as MatchReview)
    : null;
}

export async function comparePlayers(playerIds: string[]): Promise<ComparedPlayer[]> {
  const answer = await invoke<unknown>("compare_players", { playerIds });
  return Array.isArray(answer) ? (answer as ComparedPlayer[]) : [];
}
