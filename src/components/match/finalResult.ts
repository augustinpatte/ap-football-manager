import type { FixtureData } from "../../store/gameStore";
import type { CompactMatchEventData } from "../../store/types";
import type { MatchEvent, MatchSnapshot, SubstitutionRecord } from "./types";

type StoredResult = NonNullable<FixtureData["result"]>;

interface FinalGoals {
  homeGoals: number;
  awayGoals: number;
  events: MatchEvent[];
  /**
   * The home side's share of the ball, in per cent, as the engine's report measured it. Absent for
   * a result that carries none (a managed match): the snapshot's own is then left alone.
   */
  homePossession?: number;
}

interface SettleInput {
  /** The fixture as the career now holds it; its `result` is authoritative once finalised. */
  fixture: FixtureData | null;
  /** The match has been applied to the career (by the backend's one finalisation). */
  finalized: boolean;
  /** What a quick simulation, a 2D replay or a managed match handed back, if one ran. */
  spatialResult: FinalGoals | null;
}

/**
 * Phases in which the classic live engine has played the match out. A snapshot in any other phase
 * was taken while the match was still going: it is a view of the match that may be older than the
 * report, whatever its score happens to read.
 */
export const PLAYED_OUT_PHASES = new Set(["FullTime", "ExtraTimeEnd", "Finished"]);
// Possession is a different question: the engine measures it only once it reports "Finished", so a
// snapshot in a played-out phase that is not "Finished" has events to keep but no possession of its own.

function sameMarks(a: Record<string, number> | undefined, b: Record<string, number>): boolean {
  const own = a ?? {};
  const keys = Object.keys(b);
  return Object.keys(own).length === keys.length && keys.every((id) => own[id] === b[id]);
}

function goalEventsFromScorers(result: StoredResult): MatchEvent[] {
  const goals = (side: "Home" | "Away", scorers: StoredResult["home_scorers"]): MatchEvent[] =>
    scorers.map((scorer) => ({
      minute: scorer.minute,
      event_type: "Goal",
      side,
      zone: "",
      player_id: scorer.player_id,
      secondary_player_id: null,
    }));
  return [...goals("Home", result.home_scorers), ...goals("Away", result.away_scorers)].sort(
    (a, b) => a.minute - b.minute,
  );
}

function matchEventFromCompact(event: CompactMatchEventData): MatchEvent {
  return {
    minute: event.minute,
    event_type: event.event_type,
    side: event.side,
    zone: "",
    player_id: event.player_id,
    secondary_player_id: event.secondary_player_id,
    ...(event.own_goal_by ? { detail: { OwnGoal: { by: event.own_goal_by } } } : {}),
  };
}

/**
 * What the career recorded of the match, as events: the stored report's goals, penalty misses,
 * cards, injuries and substitutions, or (for a result saved before reports existed) the scorers
 * alone. The report keeps only those kinds, so this list is a record of the match's key moments,
 * never its whole timeline: nothing may count shots or fouls from it.
 */
export function eventsFromStoredResult(result: StoredResult): MatchEvent[] {
  const recorded = result.report?.events;
  if (!recorded) return goalEventsFromScorers(result);
  return recorded.map(matchEventFromCompact).sort((a, b) => a.minute - b.minute);
}

/** The substitutions a stored report recorded (`player_id` is the player on, the other the one off). */
function substitutionsFromStoredResult(result: StoredResult): SubstitutionRecord[] {
  return (result.report?.events ?? [])
    .filter((event) => event.event_type === "Substitution")
    .flatMap((event) =>
      event.player_id && event.secondary_player_id
        ? [
            {
              minute: event.minute,
              side: event.side,
              player_on_id: event.player_id,
              player_off_id: event.secondary_player_id,
            },
          ]
        : [],
    );
}

/**
 * The snapshot the screens after full time must read.
 *
 * Only the classic live path keeps its snapshot up to date. A quick simulation, a 2D replay and a
 * managed match all finish elsewhere and leave the page holding the pre-match 0-0 snapshot, so a
 * screen that reads `snapshot.home_score` after the match talks about a different match than the
 * one just played. The score comes from the finalised fixture, then from the response that
 * finalised it, and only then from the snapshot; goal events follow the same order and a stale
 * snapshot's events are never kept against a different score.
 */
export function settleSnapshot(snapshot: MatchSnapshot, input: SettleInput): MatchSnapshot {
  if (!input.finalized) return snapshot;

  const stored = input.fixture?.result ?? null;
  const homeGoals = stored?.home_goals ?? input.spatialResult?.homeGoals ?? snapshot.home_score;
  const awayGoals = stored?.away_goals ?? input.spatialResult?.awayGoals ?? snapshot.away_score;
  const snapshotAgrees = homeGoals === snapshot.home_score && awayGoals === snapshot.away_score;

  let events: MatchEvent[] = [];
  if (input.spatialResult && input.spatialResult.events.length > 0) {
    events = input.spatialResult.events;
  } else if (
    snapshotAgrees &&
    snapshot.events.length > 0 &&
    (PLAYED_OUT_PHASES.has(snapshot.phase) || !stored)
  ) {
    // An unfinished snapshot whose score happens to equal the final one has not seen every goal;
    // only one the engine played out, or one with no stored result to contradict it, is kept.
    events = snapshot.events;
  } else if (stored) {
    events = eventsFromStoredResult(stored);
  }

  // The pre-match snapshot's possession is a 50/50 placeholder; the engine's report is the match's,
  // and the one the career stored is the same report when the page is opened again later.
  const reported =
    input.spatialResult?.homePossession ?? stored?.report?.home_stats.possession_pct ?? undefined;
  const possession =
    reported === undefined
      ? {}
      : { home_possession_pct: reported, away_possession_pct: 100 - reported };
  const possessionAgrees =
    reported === undefined ||
    (snapshot.home_possession_pct === reported &&
      snapshot.away_possession_pct === 100 - reported &&
      snapshot.possession_available !== false);
  // A snapshot the live engine finished measured its own possession; any other one is the
  // pre-match placeholder, and with no report to replace it nothing measured the match's.
  const unmeasured = reported === undefined && snapshot.phase !== "Finished";
  // The stored report's marks are the match's own; a snapshot's are only a view of it, possibly an
  // older one, so they give way. A report that rated nobody contradicts nothing.
  const storedMarks = stored?.report?.player_ratings;
  const marks =
    storedMarks &&
    Object.keys(storedMarks).length > 0 &&
    !sameMarks(snapshot.player_ratings, storedMarks)
      ? { player_ratings: storedMarks }
      : {};
  // A snapshot the engine played out knows its own substitutions; any other is the pre-match one,
  // which made none, so the stored report's record of them is the match's.
  const reportedSubstitutions =
    stored?.report && !PLAYED_OUT_PHASES.has(snapshot.phase)
      ? substitutionsFromStoredResult(stored)
      : null;
  const substitutionsAgree =
    reportedSubstitutions === null ||
    JSON.stringify(reportedSubstitutions) === JSON.stringify(snapshot.substitutions);
  if (
    snapshotAgrees &&
    events === snapshot.events &&
    possessionAgrees &&
    !unmeasured &&
    substitutionsAgree &&
    Object.keys(marks).length === 0
  ) {
    return snapshot;
  }
  return {
    ...snapshot,
    home_score: homeGoals,
    away_score: awayGoals,
    events,
    ...possession,
    // Authoritative possession ends an earlier "nobody measured it".
    ...(reported !== undefined && snapshot.possession_available === false
      ? { possession_available: true }
      : {}),
    ...marks,
    ...(reportedSubstitutions ? { substitutions: reportedSubstitutions } : {}),
    ...(unmeasured ? { possession_available: false } : {}),
  };
}
