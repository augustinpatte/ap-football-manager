import { invoke } from "@tauri-apps/api/core";

export interface LeagueResult {
  competitionId: string;
  name: string;
  position: number;
  teams: number;
  points: number;
  won: number;
  drawn: number;
  lost: number;
  goalsFor: number;
  goalsAgainst: number;
  championId: string;
  championName: string;
}

export interface CompetitionResult {
  competitionId: string;
  name: string;
  championId: string;
  championName: string;
  won: boolean;
}

export interface ObjectiveResult {
  /** `LeaguePosition`, `Wins`, `GoalsScored` or `FinancialStability`, the objectives screen's own names. */
  objectiveType: string;
  target: number;
  met: boolean;
}

export interface PlayerLine {
  playerId: string;
  name: string;
  value: number;
  appearances: number;
}

export interface MatchLine {
  fixtureId: string;
  competitionId: string;
  date: string;
  opponentId: string;
  goalsFor: number;
  goalsAgainst: number;
  home: boolean;
}

export interface MilestoneLine {
  key: string;
  kind: string;
  subject: "player" | "club" | "manager";
  subjectId: string;
  subjectName: string;
  date: string;
  competitionId: string;
  value: number;
  detail: string;
}

export interface MoveLine {
  playerId: string;
  name: string;
  date: string;
  otherClubId: string;
  fee: number | null;
  loan: boolean;
}

export interface Transfers {
  arrivals: MoveLine[];
  departures: MoveLine[];
  netFeesReceived: number;
}

export interface PreviousSeason {
  season: number;
  position: number;
  points: number;
  goalsFor: number;
  goalsAgainst: number;
}

/** The review of one finished season of the manager's club; the backend writes it once. */
export interface SeasonReview {
  season: number;
  clubId: string;
  clubName: string;
  managerId: string;
  managerName: string;
  managerFrom: string | null;
  partialTenure: boolean;
  league: LeagueResult | null;
  divisionMove: "stayed" | "promoted" | "relegated";
  nextDivisionId: string;
  nextDivisionName: string;
  competitions: CompetitionResult[];
  objectives: ObjectiveResult[];
  topScorer: PlayerLine | null;
  assistLeader: PlayerLine | null;
  bestRated: PlayerLine | null;
  academyBreakthrough: PlayerLine | null;
  mostImproved: PlayerLine | null;
  largestWin: MatchLine | null;
  milestones: MilestoneLine[];
  transfers: Transfers | null;
  squad: { arrived: number; left: number; promotedFromAcademy: number };
  previous: PreviousSeason | null;
  /** Parts of the review the game could not establish for the season, by name. */
  unavailable: string[];
  sealed: boolean;
}

export interface SeasonReviewListing {
  season: number;
  clubName: string;
}

function isReview(value: unknown): value is SeasonReview {
  return (
    typeof value === "object" && value !== null && Array.isArray((value as SeasonReview).milestones)
  );
}

export async function getSeasonReview(season: number): Promise<SeasonReview | null> {
  const answer = await invoke<unknown>("get_season_review", { season });
  return isReview(answer) ? answer : null;
}

export async function getSeasonReviewSeasons(): Promise<SeasonReviewListing[]> {
  const answer = await invoke<unknown>("get_season_review_seasons");
  return Array.isArray(answer) ? (answer as SeasonReviewListing[]) : [];
}
