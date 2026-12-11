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
  /** The last knockout round the club played; empty when the archive has no rounds for it. */
  furthestRoundId: string;
  furthestRoundName: string;
  /** Played the final and lost it; only ever set when the rounds are known. */
  runnerUp: boolean;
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
  /** `null` is "no fee was recorded", which is not a free move. */
  fee: number | null;
  loan: boolean;
  /** A loan bought out at the end of it: a permanent arrival of its own. */
  conversion: boolean;
  /** The player has retired since; he is no longer on the club's books. */
  retired: boolean;
}

export interface Transfers {
  arrivals: MoveLine[];
  departures: MoveLine[];
  netFeesReceived: number;
  netLoanFeesReceived: number;
  permanentMovesWithoutFee: number;
}

export interface CashLine {
  kind: string;
  amount: number;
}

/** The season's money from the cash journal, in euros; absent when the journal could not establish it. */
export interface SeasonFinances {
  income: number;
  expenses: number;
  netCashMovement: number;
  closingCash: number;
  openingCash: number | null;
  playerWages: number;
  staffWages: number;
  /** Transfer fees paid out and taken in as the cash moved (installments as paid), both positive. */
  transferFeesPaid: number;
  transferFeesReceived: number;
  lines: CashLine[];
}

/** What the leader lines count: `seasonCounters` is a review from before club-by-club counting. */
export type LeaderScope = "seasonCounters" | "clubCompetitive";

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
  startedOn: string;
  endedOn: string;
  league: LeagueResult | null;
  divisionMove: "stayed" | "promoted" | "relegated";
  nextDivisionId: string;
  nextDivisionName: string;
  competitions: CompetitionResult[];
  objectives: ObjectiveResult[];
  leaderScope: LeaderScope;
  /** The club's competitive matches the leader lines cover. */
  leaderMatches: number;
  leaderFrom: string | null;
  topScorer: PlayerLine | null;
  assistLeader: PlayerLine | null;
  bestRated: PlayerLine | null;
  academyBreakthrough: PlayerLine | null;
  mostImproved: PlayerLine | null;
  largestWin: MatchLine | null;
  milestones: MilestoneLine[];
  transfers: Transfers | null;
  finances: SeasonFinances | null;
  squad: { arrived: number; left: number; promotedFromAcademy: number };
  previous: PreviousSeason | null;
  /** Parts of the review the game could not establish for the season, by name. */
  unavailable: string[];
  sealed: boolean;
  /** Detail dropped from an old review to keep the career archive small (`transferLines`, `milestones`). */
  compacted: string[];
}

/** One retained review; `(clubId, season)` is its identity, the year alone is not. */
export interface SeasonReviewListing {
  season: number;
  clubId: string;
  clubName: string;
  managerName: string;
  partialTenure: boolean;
  sealed: boolean;
}

function isReview(value: unknown): value is SeasonReview {
  return (
    typeof value === "object" && value !== null && Array.isArray((value as SeasonReview).milestones)
  );
}

/** One review by its identity; the manager's current club when no club is named. */
export async function getSeasonReview(
  season: number,
  clubId: string | null = null,
): Promise<SeasonReview | null> {
  const answer = await invoke<unknown>("get_season_review", { season, clubId });
  return isReview(answer) ? answer : null;
}

/** The reviews the career holds, newest first; every club's unless one is named. */
export async function getSeasonReviewSeasons(
  clubId: string | null = null,
): Promise<SeasonReviewListing[]> {
  const answer = await invoke<unknown>("get_season_review_seasons", { clubId });
  return Array.isArray(answer) ? (answer as SeasonReviewListing[]) : [];
}
