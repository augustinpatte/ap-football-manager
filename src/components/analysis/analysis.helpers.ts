import type { PassFigures, PlayerRow } from "../../services/analysisService";
import type { Rank, RankMetric } from "../../services/teamAnalysisService";

/** A figure to at most two decimals, without trailing zeros: `1.3`, `2`, `0.07`. */
export function figure(value: number): string {
  return String(Math.round(value * 100) / 100);
}

/** A 0..1 ratio as a percentage with one decimal at most. */
export function ratioPercent(ratio: number): string {
  return `${Math.round(ratio * 1000) / 10}%`;
}

/** A percentage already in percent (possession, pass accuracy). */
export function percent(value: number): string {
  return `${Math.round(value * 10) / 10}%`;
}

/** Ratings in the order they were given, oldest first: `6.4 → 7.1`. */
export function ratingRun(ratings: number[]): string {
  return ratings.map((rating) => rating.toFixed(1)).join(" → ");
}

/** Minutes before a player's rates are worth reading; Rust `PER_90_MIN_MINUTES`. */
export const RATE_MINUTES = 270;

/** How a ranked figure is written: a percentage for possession, plain numbers otherwise. */
export function rankValue(rank: Rank): string {
  const asPercent: RankMetric[] = ["possession"];
  return asPercent.includes(rank.metric) ? percent(rank.value) : figure(rank.value);
}

type Translate = (key: string, options?: Record<string, string | number>) => string;

/** One sentence per pass definition in the row, each over its own minutes. */
export function passSplitLines(t: Translate, split: PassFigures[]): string[] {
  return split.map((entry) =>
    t(`analysis.players.passSplit.${entry.family}`, {
      completed: entry.completed,
      attempted: entry.attempted,
      accuracy: entry.accuracy === null ? "—" : percent(entry.accuracy),
      minutes: entry.minutes,
    }),
  );
}

/** The short name of the definition a row's passes follow, or that it mixes more than one. */
export function passDefinitionLabel(t: Translate, row: PlayerRow): string | null {
  if (row.passSplit.length > 1) return t("analysis.players.passDefinitionValue.mixed");
  const only = row.passSplit[0];
  return only ? t(`analysis.players.passDefinitionValue.${only.family}`) : null;
}
