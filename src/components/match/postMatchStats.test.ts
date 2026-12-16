import { describe, expect, it } from "vitest";

import type { CompactMatchReportData } from "../../store/types";
import { resolveMatchStatistics } from "./postMatchStats";
import type { MatchEvent } from "./types";

const report = (over: Partial<CompactMatchReportData> = {}): CompactMatchReportData => ({
  total_minutes: 90,
  home_stats: {
    possession_pct: 47,
    shots: 11,
    shots_on_target: 3,
    fouls: 3,
    corners: 0,
    yellow_cards: 1,
    red_cards: 0,
  },
  away_stats: {
    possession_pct: 53,
    shots: 16,
    shots_on_target: 9,
    fouls: 4,
    corners: 1,
    yellow_cards: 0,
    red_cards: 1,
  },
  events: [],
  ...over,
});

const event = (
  event_type: string,
  side: "Home" | "Away",
  over: Partial<MatchEvent> = {},
): MatchEvent => ({
  minute: 10,
  event_type,
  side,
  zone: "",
  player_id: null,
  secondary_player_id: null,
  ...over,
});

describe("resolveMatchStatistics", () => {
  /**
   * Given a stored report that recorded 11 and 16 shots and an event list holding only the goals
   * When the statistics are resolved
   * Then the report's figures are the match's, whatever the thin event list would add up to.
   */
  it("reads every recorded figure from the stored report, not from the events", () => {
    const stats = resolveMatchStatistics({
      report: report(),
      events: [event("Goal", "Away"), event("Goal", "Away")],
      eventsAreComplete: false,
    });
    expect(stats.source).toBe("report");
    expect(stats.home).toEqual({
      shots: 11,
      shotsOnTarget: 3,
      fouls: 3,
      corners: 0,
      yellowCards: 1,
      redCards: 0,
    });
    expect(stats.away.shots).toBe(16);
    expect(stats.away.redCards).toBe(1);
  });

  /**
   * Given a stored report and a complete event list that disagree
   * When the statistics are resolved
   * Then the report still wins: one authoritative source, never a blend.
   */
  it("prefers the stored report even when a complete event list is offered", () => {
    const stats = resolveMatchStatistics({
      report: report(),
      events: [event("ShotSaved", "Home")],
      eventsAreComplete: true,
    });
    expect(stats.home.shots).toBe(11);
  });

  /**
   * Given no stored report and a complete engine timeline with a missed penalty and a shot on target
   * When the statistics are resolved
   * Then the missed penalty is a shot, goals and penalty goals are shots on target, and a second
   *      yellow is a caution, exactly as the engine's own report counts them.
   */
  it("counts a complete timeline the way the engine's report does", () => {
    const stats = resolveMatchStatistics({
      report: null,
      events: [
        event("Goal", "Home"),
        event("PenaltyGoal", "Home"),
        event("PenaltyMiss", "Home"),
        event("ShotOnTarget", "Home"),
        event("ShotSaved", "Home"),
        event("ShotOffTarget", "Home"),
        event("ShotBlocked", "Home"),
        event("Foul", "Away"),
        event("Corner", "Home"),
        event("YellowCard", "Away"),
        event("SecondYellow", "Away"),
        event("RedCard", "Away"),
      ],
      eventsAreComplete: true,
    });
    expect(stats.source).toBe("events");
    expect(stats.home).toMatchObject({ shots: 7, shotsOnTarget: 4, corners: 1 });
    expect(stats.away).toMatchObject({ fouls: 1, yellowCards: 2, redCards: 1, shots: 0 });
  });

  /**
   * Given two different players sent off, one by a second yellow and one by a straight red
   * Then the timeline counts two dismissals.
   */
  it("counts every dismissal, however it came", () => {
    const stats = resolveMatchStatistics({
      report: null,
      events: [
        event("SecondYellow", "Home", { player_id: "p1" }),
        event("RedCard", "Home", { player_id: "p2" }),
      ],
      eventsAreComplete: true,
    });
    expect(stats.home.redCards).toBe(2);
  });

  /**
   * Given a report stored with no red card in its totals, though its timeline sends a man off on a
   * second yellow
   * Then the figure is the dismissal the timeline records.
   */
  it("reads a second-yellow dismissal an old report left out of its total", () => {
    const stored = report();
    const stats = resolveMatchStatistics({
      report: {
        ...stored,
        events: [
          {
            minute: 70,
            event_type: "SecondYellow",
            side: "Home",
            player_id: "p1",
            secondary_player_id: null,
          },
        ],
      },
      events: [],
      eventsAreComplete: false,
    });
    expect(stats.home.redCards).toBe(1);
  });

  /**
   * Given neither a stored report nor a complete timeline
   * When the statistics are resolved
   * Then nothing is invented: every figure is unavailable, not zero.
   */
  it("reports a figure nobody recorded as unavailable rather than zero", () => {
    const stats = resolveMatchStatistics({
      report: null,
      events: [event("Goal", "Home")],
      eventsAreComplete: false,
    });
    expect(stats.source).toBe("unavailable");
    expect(stats.home.shots).toBeNull();
    expect(stats.away.fouls).toBeNull();
    expect(stats.home.corners).toBeNull();
  });

  /**
   * Given an own goal in a complete timeline
   * When the statistics are resolved
   * Then it is nobody's shot: it counts for the side it favours on the scoreboard only.
   */
  it("does not count an own goal as a shot", () => {
    const stats = resolveMatchStatistics({
      report: null,
      events: [event("Goal", "Home", { detail: { OwnGoal: { by: "a1" } } })],
      eventsAreComplete: true,
    });
    expect(stats.home.shots).toBe(0);
  });
});
