import type { PassFamilyName, PassFigures, PositionGroup } from "../../services/analysisService";
import type { PlayerData, TeamData } from "../../store/gameStore";
import type { TOptions } from "i18next";
import { weeklyWageAmount } from "../../lib/finance";
import { formatVal, formatWeeklyWage } from "../../lib/helpers";
import { getAttributeValueClassName } from "../../lib/playerAttributeDisplay";
import { resolveInjuryName } from "../../lib/injury";

type TranslateFn = (key: string, options?: TOptions) => string;

interface PlayerAdvancedMetric {
  total: number;
  per90: number | null;
  percentile: number | null;
}

interface PlayerAdvancedPassMetric {
  completed: number;
  attempted: number;
  accuracy: number | null;
  percentile: number | null;
  /** The one definition of a pass the figures follow; null when mixed or not recorded. */
  family?: PassFamilyName | null;
  /** The passes by definition when more than one is present. */
  split?: PassFigures[];
  /**
   * Passes attempted that no definition can claim: in none of the figures above, and said so
   * rather than added to a definition they may not belong to.
   */
  unattributedAttempted?: number;
}

/** The competition edition and position the figures are read in; the backend names them. */
export interface PercentilePeerGroup {
  competitionId: string;
  competitionName: string;
  competitionNameKey: string | null;
  countryId: string | null;
  season: number;
  position: PositionGroup | null;
  /** Players of that group with the minutes to be ranked, this one included when he has them. */
  peers: number;
  minutesRequired: number;
}

export type NoPercentile =
  | "noLeague"
  | "noMatches"
  | "notMeasured"
  | "tooFewMinutes"
  | "tooFewPeers";

export interface PlayerCareerTotals {
  minutes: number;
  shots: number;
  shotsOnTarget: number;
  /** The career's passes by definition of a pass: never one pooled count. */
  passSplit: PassFigures[];
  /** Passes attempted that no definition can claim. */
  passesUnattributedAttempted: number;
  tacklesWon: number;
  interceptions: number;
  foulsCommitted: number;
}

export interface PlayerAdvancedStatsSummary {
  percentileEligible: boolean;
  /** Why no percentile is given; absent in the squad-data fallback. */
  noPercentile?: NoPercentile | null;
  /** Set when the metrics are this season's in that competition, else they are career totals. */
  peerGroup: PercentilePeerGroup | null;
  /** Every recorded match, when the metrics are the season's. */
  career?: PlayerCareerTotals | null;
  /** Decided by the backend; the squad-data fallback cannot know it. */
  seasonRatingRated: boolean;
  /**
   * False when no minute of the season had its shots, passes and tackles recorded (a club the
   * game simulates in the background). The metrics are then empty, not zero.
   */
  detailRecorded: boolean;
  metrics: {
    shots: PlayerAdvancedMetric;
    shotsOnTarget: PlayerAdvancedMetric;
    passes: PlayerAdvancedPassMetric;
    tacklesWon: PlayerAdvancedMetric;
    interceptions: PlayerAdvancedMetric;
    foulsCommitted: PlayerAdvancedMetric;
  };
}

export function getPlayerTeamName(
  teams: TeamData[],
  teamId: string | null,
  labels: {
    freeAgent: string;
    unknown: string;
  },
): string {
  if (!teamId) {
    return labels.freeAgent;
  }

  return teams.find((team) => team.id === teamId)?.name ?? labels.unknown;
}

export function formatPlayerMarketValue(value: number): string {
  return formatVal(value);
}

export function formatPlayerWage(weeklyWage: number): string {
  return formatWeeklyWage(weeklyWageAmount(weeklyWage));
}

/** The compact form for the profile's header tiles. */
export function formatPlayerWageCompact(weeklyWage: number): string {
  return formatWeeklyWage(weeklyWage, "compact");
}

export function getAttributeColorClass(value: number): string {
  return getAttributeValueClassName(value);
}

export function resolvePlayerInjuryName(injuryName: string, translate: TranslateFn): string {
  return resolveInjuryName(injuryName, translate);
}

function statValue(value: number | undefined): number {
  return value ?? 0;
}

function roundTo(value: number, digits: number): number {
  const factor = 10 ** digits;
  return Math.round(value * factor) / factor;
}

function calculatePer90(total: number, minutesPlayed: number): number | null {
  if (minutesPlayed <= 0) {
    return null;
  }

  return roundTo((total * 90) / minutesPlayed, 1);
}

/**
 * What the squad data alone can say before the backend's overview arrives: totals and per-90
 * rates, no percentiles. Percentiles need a league peer group and each stat's direction, which
 * only the backend defines, so none is guessed here.
 */
export function buildPlayerAdvancedStats(player: PlayerData): PlayerAdvancedStatsSummary {
  // The detailed minutes are what the counters below cover; a payload that predates the count
  // is read as fully detailed, as the backend does when it loads such a save.
  const minutesPlayed = statValue(
    player.stats.detail_minutes_played ?? player.stats.minutes_played,
  );
  const shots = statValue(player.stats.shots);
  const shotsOnTarget = statValue(player.stats.shots_on_target);
  const passesAttempted = statValue(player.stats.passes_attempted);
  const tacklesWon = statValue(player.stats.tackles_won);
  const interceptions = statValue(player.stats.interceptions);
  const foulsCommitted = statValue(player.stats.fouls_committed);

  return {
    percentileEligible: false,
    peerGroup: null,
    seasonRatingRated: false,
    detailRecorded: minutesPlayed > 0,
    metrics: {
      shots: { total: shots, per90: calculatePer90(shots, minutesPlayed), percentile: null },
      shotsOnTarget: {
        total: shotsOnTarget,
        per90: calculatePer90(shotsOnTarget, minutesPlayed),
        percentile: null,
      },
      passes: {
        // The fallback totals carry no engine, and a season can mix two definitions: no count or
        // rate is made of them, and they are said to be unattributed (as the backend says).
        completed: 0,
        attempted: 0,
        accuracy: null,
        percentile: null,
        family: null,
        split: [],
        unattributedAttempted: passesAttempted,
      },
      tacklesWon: {
        total: tacklesWon,
        per90: calculatePer90(tacklesWon, minutesPlayed),
        percentile: null,
      },
      interceptions: {
        total: interceptions,
        per90: calculatePer90(interceptions, minutesPlayed),
        percentile: null,
      },
      foulsCommitted: {
        total: foulsCommitted,
        per90: calculatePer90(foulsCommitted, minutesPlayed),
        percentile: null,
      },
    },
  };
}
