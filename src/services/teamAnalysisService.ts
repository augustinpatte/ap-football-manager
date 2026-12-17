import { invoke } from "@tauri-apps/api/core";

export type CompetitionScope = "competitive" | "league" | "cup" | "continental";
export type Venue = "any" | "home" | "away";
export type Benchmark = "competition" | "worldwide";

/** What is asked of the backend; every part but the team is optional. */
export interface AnalysisQuery {
  teamId: string;
  /** The season as the recorded lines carry it; the latest when absent. */
  season?: number;
  competition: CompetitionScope;
  /** One competition of the season, when the question is about it alone. */
  competitionId?: string;
  /** The clubs compared with: the competition's own (the default) or the whole world's. */
  benchmark?: Benchmark;
  venue: Venue;
  /** Only the latest this many matches of the selection. */
  last?: number;
}

export type Outcome = "win" | "draw" | "loss";

export interface Detail {
  /** The matches of the selection a match engine measured; every figure here is over these. */
  measuredMatches: number;
  shots: number;
  shotsOnTarget: number;
  goalsInMeasured: number;
  passesCompleted: number;
  passesAttempted: number;
  tacklesWon: number;
  /** Measured matches whose engine counted tackles. */
  tackleMatches: number;
  interceptions: number;
  shotsPerMatch: number | null;
  goalsPerMeasuredMatch: number | null;
  tacklesPerMatch: number | null;
  interceptionsPerMatch: number | null;
  /** Goals per shot, 0 to 1. */
  conversion: number | null;
  /** Shots on target per shot, 0 to 1. */
  accuracy: number | null;
  /** Average possession in percent. */
  possession: number | null;
  /** Pass completion in percent; null when the counted lines follow more than one definition. */
  passAccuracy: number | null;
  /** The pass counts by definition (`chain`, `spatial`, `unknown`), one entry per definition. */
  passSplit?: PassSplit[];
}

/** Pass counts of one definition: never added to, averaged with or ranked against another's. */
export interface PassSplit {
  family: "chain" | "spatial" | "unknown";
  matches: number;
  completed: number;
  attempted: number;
  perMatch: number | null;
  accuracy: number | null;
}

export interface Summary {
  played: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  cleanSheets: number;
  goalsForPerMatch: number | null;
  goalsAgainstPerMatch: number | null;
  leaguePlayed: number;
  leaguePoints: number;
  pointsPerLeagueMatch: number | null;
  detail: Detail;
}

export interface MatchRow {
  fixtureId: string;
  season: number;
  date: string;
  competition: string;
  competitionId: string | null;
  home: boolean;
  opponentId: string;
  goalsFor: number;
  goalsAgainst: number;
  outcome: Outcome;
  /** Points for a domestic league match; `null` for any other. */
  points: number | null;
  measured: boolean;
  shots: number | null;
  shotsOnTarget: number | null;
  possession: number | null;
}

export interface TrendPoint {
  date: string;
  goalsFor: number;
  goalsAgainst: number;
  points: number | null;
  shots: number | null;
}

export type RankMetric =
  | "goalsForPerMatch"
  | "goalsAgainstPerMatch"
  | "pointsPerLeagueMatch"
  | "shotsPerMatch"
  | "possession";

export interface Rank {
  metric: RankMetric;
  value: number;
  /** 1 is best; clubs with an equal figure share a rank. */
  rank: number;
  of: number;
  direction: "higherIsBetter" | "lowerIsBetter";
}

export type NoStanding =
  | "scopeMixed"
  | "windowIsPartial"
  | "venueSplit"
  | "tooFewMatches"
  | "competitionUnknown"
  | "severalCompetitions";

export interface Cohort {
  worldwide: boolean;
  kind: CompetitionScope;
  competitionId: string | null;
}

export interface ClubFigures {
  teamId: string;
  summary: Summary;
}

export interface Standing {
  cohort: Cohort;
  ranks: Rank[];
  /** The compared clubs of a competition; empty for the worldwide benchmark. */
  clubs: ClubFigures[];
  minMatches: number;
}

export interface CompetitionPlayed {
  competitionId: string;
  kind: CompetitionScope;
  matches: number;
}

export interface TeamAnalysis {
  teamId: string;
  season: number;
  seasonsAvailable: number[];
  competitions: CompetitionPlayed[];
  /** Competitive matches whose competition the records do not say. */
  unidentifiedMatches: number;
  matches: MatchRow[];
  summary: Summary;
  home: Summary;
  away: Summary;
  trend: TrendPoint[];
  standing: Standing | null;
  noStanding: NoStanding | null;
}

function isAnalysis(value: unknown): value is TeamAnalysis {
  return (
    typeof value === "object" &&
    value !== null &&
    Array.isArray((value as TeamAnalysis).matches) &&
    typeof (value as TeamAnalysis).summary === "object"
  );
}

/** The analysis of one team, or `null` when the club has no recorded match. */
export async function getTeamAnalysis(query: AnalysisQuery): Promise<TeamAnalysis | null> {
  const answer = await invoke<unknown>("get_team_analysis", { query });
  return isAnalysis(answer) ? answer : null;
}
