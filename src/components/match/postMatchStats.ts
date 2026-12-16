import type { CompactMatchReportData } from "../../store/types";
import type { MatchEvent } from "./types";

/** A recorded figure, or `null` when nothing recorded it: an unknown is never shown as zero. */
export type StatCount = number | null;

export interface TeamStatLine {
  shots: StatCount;
  shotsOnTarget: StatCount;
  fouls: StatCount;
  corners: StatCount;
  yellowCards: StatCount;
  redCards: StatCount;
}

export interface MatchStatistics {
  /**
   * Where the figures come from: the career's stored report (the match's own record), a timeline
   * known to hold every event, or nowhere.
   */
  source: "report" | "events" | "unavailable";
  home: TeamStatLine;
  away: TeamStatLine;
}

interface StatisticsInput {
  /** The compact report the backend stored with the fixture's result, when there is one. */
  report: CompactMatchReportData | null | undefined;
  events: MatchEvent[];
  /**
   * The events are the engine's whole timeline (a classic live match played out), not the goals a
   * stored score implies or the key events a screen kept. Only then may they be counted.
   */
  eventsAreComplete: boolean;
}

const UNKNOWN: TeamStatLine = {
  shots: null,
  shotsOnTarget: null,
  fouls: null,
  corners: null,
  yellowCards: null,
  redCards: null,
};

const SHOT_EVENTS = new Set([
  "Goal",
  "PenaltyGoal",
  "PenaltyMiss",
  "ShotOnTarget",
  "ShotSaved",
  "ShotOffTarget",
  "ShotBlocked",
]);
const ON_TARGET_EVENTS = new Set(["Goal", "PenaltyGoal", "ShotOnTarget", "ShotSaved"]);

function isOwnGoal(event: MatchEvent): boolean {
  return Boolean(event.detail && "OwnGoal" in event.detail);
}

/**
 * The players a timeline sends off, once each: a red card or a second yellow. The same rule the
 * backend records a dismissal by (`turn::post_match::dismissals_of`).
 */
function countDismissals(events: { event_type: string; player_id: string | null }[]): number {
  return new Set(
    events
      .filter((e) => e.event_type === "RedCard" || e.event_type === "SecondYellow")
      .map((e) => e.player_id),
  ).size;
}

/**
 * The engine report's own accumulation rule (`engine/src/report.rs`), for one side of a timeline,
 * except that a red card total counts every dismissal.
 */
export function countTimeline(events: MatchEvent[], side: "Home" | "Away"): TeamStatLine {
  const own = events.filter((event) => event.side === side);
  const count = (matches: (event: MatchEvent) => boolean) => own.filter(matches).length;
  return {
    shots: count((e) => SHOT_EVENTS.has(e.event_type) && !isOwnGoal(e)),
    shotsOnTarget: count((e) => ON_TARGET_EVENTS.has(e.event_type) && !isOwnGoal(e)),
    fouls: count((e) => e.event_type === "Foul"),
    corners: count((e) => e.event_type === "Corner"),
    yellowCards: count((e) => e.event_type === "YellowCard" || e.event_type === "SecondYellow"),
    redCards: countDismissals(own),
  };
}

/**
 * A report stored before dismissals were counted left a second yellow out of its red-card total, so
 * its own card events are read beside the total.
 */
function fromReportStats(report: CompactMatchReportData, side: "Home" | "Away"): TeamStatLine {
  const stats = side === "Home" ? report.home_stats : report.away_stats;
  const sentOff = countDismissals((report.events ?? []).filter((e) => e.side === side));
  return {
    shots: stats.shots,
    shotsOnTarget: stats.shots_on_target,
    fouls: stats.fouls,
    corners: stats.corners,
    yellowCards: stats.yellow_cards,
    redCards: Math.max(stats.red_cards, sentOff),
  };
}

/**
 * The statistics the post-match page shows. The stored report is the match's own record and is
 * used whole; a timeline is counted only when it is known to be complete (a stored result's goals,
 * or the key events a screen kept, would silently under-count); otherwise the figure is unknown.
 */
export function resolveMatchStatistics(input: StatisticsInput): MatchStatistics {
  if (input.report) {
    return {
      source: "report",
      home: fromReportStats(input.report, "Home"),
      away: fromReportStats(input.report, "Away"),
    };
  }
  if (input.eventsAreComplete) {
    return {
      source: "events",
      home: countTimeline(input.events, "Home"),
      away: countTimeline(input.events, "Away"),
    };
  }
  return { source: "unavailable", home: UNKNOWN, away: UNKNOWN };
}
