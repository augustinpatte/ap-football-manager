import type { CompactMatchReportData } from "../../store/types";

/** The shortest clock a match shows after extra time: 90 minutes plus two 15-minute periods. */
const EXTRA_TIME_MINIMUM_CLOCK = 120;

/**
 * Whether a stored match report records extra time. The engine's recorded flag decides. A report
 * saved before the flag existed has none, and only a clock no regulation match can reach reads as
 * extra time. Mirrors `CompactMatchReport::went_to_extra_time` in `domain`: one rule, not a second.
 */
export function wentToExtraTime(
  report: Pick<CompactMatchReportData, "total_minutes" | "extra_time_played"> | null | undefined,
): boolean {
  if (!report) return false;
  if (report.extra_time_played != null) return report.extra_time_played;
  return (report.total_minutes ?? 0) >= EXTRA_TIME_MINIMUM_CLOCK;
}
