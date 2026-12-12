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

/** How a ranked figure is written: percentages for the three that are, plain numbers otherwise. */
export function rankValue(rank: Rank): string {
  const asPercent: RankMetric[] = ["possession", "passAccuracy"];
  return asPercent.includes(rank.metric) ? percent(rank.value) : figure(rank.value);
}
