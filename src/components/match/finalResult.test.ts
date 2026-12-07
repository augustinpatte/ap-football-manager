import { describe, expect, it } from "vitest";

import type { FixtureData } from "../../store/gameStore";
import { settleSnapshot } from "./finalResult";
import type { MatchEvent, MatchSnapshot } from "./types";

function goal(side: "Home" | "Away", minute: number, playerId: string): MatchEvent {
  return {
    minute,
    event_type: "Goal",
    side,
    zone: "Box",
    player_id: playerId,
    secondary_player_id: null,
  };
}

function snapshot(overrides: Partial<MatchSnapshot> = {}): MatchSnapshot {
  return {
    phase: "PreKickOff",
    current_minute: 0,
    home_score: 0,
    away_score: 0,
    events: [],
    home_team: { id: "home1", name: "Home FC", players: [] },
    away_team: { id: "away1", name: "Away FC", players: [] },
    ...overrides,
  } as unknown as MatchSnapshot;
}

function fixtureWith(result: NonNullable<FixtureData["result"]> | null): FixtureData {
  return { id: "fix1", status: "Completed", result } as unknown as FixtureData;
}

const storedFourTwo: NonNullable<FixtureData["result"]> = {
  home_goals: 4,
  away_goals: 2,
  home_scorers: [
    { player_id: "h1", minute: 5 },
    { player_id: "h1", minute: 30 },
    { player_id: "h2", minute: 61 },
    { player_id: "h3", minute: 88 },
  ],
  away_scorers: [
    { player_id: "a1", minute: 12 },
    { player_id: "a1", minute: 70 },
  ],
};

describe("settleSnapshot", () => {
  /**
   * Given an M12 quick simulation that finished 4-2 while the page still holds the pre-match
   *       0-0 snapshot
   * When the snapshot is settled with the simulation's result
   * Then the score and the goal events are the simulation's, not the pre-match ones.
   */
  it("replaces a pre-match 0-0 snapshot with the simulated 4-2", () => {
    const events = [goal("Home", 5, "h1"), goal("Away", 12, "a1")];

    const settled = settleSnapshot(snapshot(), {
      fixture: null,
      finalized: true,
      spatialResult: { homeGoals: 4, awayGoals: 2, events },
    });

    expect([settled.home_score, settled.away_score]).toEqual([4, 2]);
    expect(settled.events).toEqual(events);
  });

  /**
   * Given a managed match whose events were not returned but whose fixture holds the result
   * When the snapshot is settled
   * Then the score is the stored fixture result and a goal event exists for every stored scorer.
   */
  it("builds goal events from the stored fixture scorers when nothing else has them", () => {
    const settled = settleSnapshot(snapshot(), {
      fixture: fixtureWith(storedFourTwo),
      finalized: true,
      spatialResult: { homeGoals: 4, awayGoals: 2, events: [] },
    });

    expect([settled.home_score, settled.away_score]).toEqual([4, 2]);
    const goals = settled.events.filter((event) => event.event_type === "Goal");
    expect(goals.filter((event) => event.side === "Home").map((event) => event.player_id)).toEqual([
      "h1",
      "h1",
      "h2",
      "h3",
    ]);
    expect(goals.filter((event) => event.side === "Away")).toHaveLength(2);
  });

  /**
   * Given a stored fixture result that disagrees with a response's goals
   * When the snapshot is settled
   * Then the stored fixture result wins: it is what the career holds.
   */
  it("prefers the stored fixture result over the response goals", () => {
    const settled = settleSnapshot(snapshot(), {
      fixture: fixtureWith(storedFourTwo),
      finalized: true,
      spatialResult: { homeGoals: 0, awayGoals: 0, events: [] },
    });

    expect([settled.home_score, settled.away_score]).toEqual([4, 2]);
  });

  /**
   * Given a classic live match whose own snapshot already reads 4-2 with its events
   * When the snapshot is settled against the same stored result
   * Then the live events are kept as they are.
   */
  it("keeps a live snapshot's events when its score already matches the stored result", () => {
    const events = [goal("Home", 5, "h1"), goal("Away", 12, "a1")];
    const live = snapshot({ phase: "FullTime", home_score: 4, away_score: 2, events });

    const settled = settleSnapshot(live, {
      fixture: fixtureWith(storedFourTwo),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.events).toBe(events);
    expect([settled.home_score, settled.away_score]).toEqual([4, 2]);
  });

  /**
   * Given a match that has not been finalised
   * When the snapshot is settled
   * Then it is returned untouched: nothing authoritative exists yet.
   */
  it("returns the snapshot unchanged before the match is finalised", () => {
    const live = snapshot({ home_score: 1, away_score: 0 });

    expect(
      settleSnapshot(live, {
        fixture: fixtureWith(storedFourTwo),
        finalized: false,
        spatialResult: null,
      }),
    ).toBe(live);
  });

  /**
   * Given a quick simulation whose engine report says the home side held 62 % of the ball, while
   *       the page still holds the pre-match snapshot whose possession is the 50/50 placeholder
   * When the snapshot is settled with the simulation's result
   * Then the possession is the engine's, and the away side's is its complement.
   */
  it("replaces the pre-match 50/50 possession with the engine's", () => {
    const settled = settleSnapshot(snapshot({ home_possession_pct: 50, away_possession_pct: 50 }), {
      fixture: null,
      finalized: true,
      spatialResult: { homeGoals: 0, awayGoals: 0, events: [], homePossession: 62 },
    });

    expect(settled.home_possession_pct).toBe(62);
    expect(settled.away_possession_pct).toBe(38);
  });

  /**
   * Given a managed match, whose result carries no possession
   * When the snapshot is settled
   * Then the snapshot's own possession is left as it was: nothing is invented.
   */
  it("leaves the possession alone when the result carries none", () => {
    const settled = settleSnapshot(snapshot({ home_possession_pct: 41, away_possession_pct: 59 }), {
      fixture: null,
      finalized: true,
      spatialResult: { homeGoals: 0, awayGoals: 0, events: [] },
    });

    expect(settled.home_possession_pct).toBe(41);
    expect(settled.away_possession_pct).toBe(59);
  });

  const reportWith = (
    possession: number,
    ratings: Record<string, number> = {},
  ): NonNullable<FixtureData["result"]> => ({
    ...storedFourTwo,
    report: {
      total_minutes: 90,
      home_stats: {
        possession_pct: possession,
        shots: 9,
        shots_on_target: 4,
        fouls: 8,
        corners: 3,
        yellow_cards: 1,
        red_cards: 0,
      },
      away_stats: {
        possession_pct: 100 - possession,
        shots: 6,
        shots_on_target: 2,
        fouls: 9,
        corners: 2,
        yellow_cards: 2,
        red_cards: 0,
      },
      events: [],
      player_ratings: ratings,
    },
  });

  /**
   * Given a match reloaded after it was played, so there is no simulation answer, whose stored
   *       report says the home side held 64 % of the ball
   * When the snapshot is settled
   * Then the possession is the stored one, not the pre-match 50/50 placeholder.
   */
  it("reads the possession from the stored report when the page is reopened", () => {
    const settled = settleSnapshot(snapshot({ home_possession_pct: 50, away_possession_pct: 50 }), {
      fixture: fixtureWith(reportWith(64)),
      finalized: true,
      spatialResult: null,
    });

    expect([settled.home_possession_pct, settled.away_possession_pct]).toEqual([64, 36]);
    expect(settled.possession_available).not.toBe(false);
  });

  /**
   * Given a stored report that kept the players' marks and a snapshot that has none
   * When the snapshot is settled
   * Then the snapshot carries those marks, so the ratings tab has numbers instead of dashes.
   */
  it("carries the stored marks into the snapshot", () => {
    const settled = settleSnapshot(snapshot(), {
      fixture: fixtureWith(reportWith(55, { h1: 8.1, a1: 5.4 })),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.player_ratings).toEqual({ h1: 8.1, a1: 5.4 });
  });

  /**
   * Given a finished snapshot whose score, events and possession already agree with the stored
   *       result, and which only lacks the marks
   * When the snapshot is settled
   * Then the stored marks are added: agreement on everything else is not a reason to keep dashes.
   */
  it("adds the stored marks to a snapshot that agrees on everything else", () => {
    const agreeing = snapshot({
      phase: "Finished",
      home_score: 4,
      away_score: 2,
      home_possession_pct: 55,
      away_possession_pct: 45,
      events: [goal("Home", 5, "h1")],
    });
    const settled = settleSnapshot(agreeing, {
      fixture: fixtureWith(reportWith(55, { h1: 8.1 })),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.player_ratings).toEqual({ h1: 8.1 });
  });

  /**
   * Given a live-played snapshot that holds marks and a stored report that holds others
   * When the snapshot is settled
   * Then the stored marks win: the stored fixture is the authoritative result, and a snapshot is a
   *   view of the match that may be older than the report.
   */
  it("replaces a snapshot's marks with the stored ones", () => {
    const live = snapshot({ phase: "Finished", player_ratings: { h1: 7.7 } });
    const settled = settleSnapshot(live, {
      fixture: fixtureWith(reportWith(55, { h1: 6.0 })),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.player_ratings).toEqual({ h1: 6.0 });
  });

  /**
   * Given a stored report with no marks (a match nobody rated) and a snapshot that has some
   * When the snapshot is settled
   * Then the snapshot's marks are left: nothing authoritative contradicts them.
   */
  it("keeps a snapshot's marks when the stored report has none", () => {
    const live = snapshot({ phase: "Finished", player_ratings: { h1: 7.7 } });
    const settled = settleSnapshot(live, {
      fixture: fixtureWith(reportWith(55, {})),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.player_ratings).toEqual({ h1: 7.7 });
  });

  /**
   * Given a stale mid-match snapshot whose score happens to equal the final result (4-2), holding
   *       the events it had seen so far, and a stored result with all six scorers
   * When the snapshot is settled
   * Then the goal events are the stored result's: a score that matches does not make an unfinished
   *   snapshot's event list complete.
   */
  it("does not keep the events of an unfinished snapshot whose score happens to match", () => {
    const stale = snapshot({
      phase: "SecondHalf",
      home_score: 4,
      away_score: 2,
      events: [goal("Home", 5, "h1")],
    });
    const settled = settleSnapshot(stale, {
      fixture: fixtureWith(storedFourTwo),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.events).toHaveLength(6);
    expect(settled.events.filter((e) => e.side === "Away")).toHaveLength(2);
  });

  /**
   * Given a stale snapshot carrying ratings, and a stored report whose ratings differ
   * When the snapshot is settled
   * Then the stored ratings are what the screens read.
   */
  it("does not let a stale snapshot's ratings override the stored ones", () => {
    const stale = snapshot({
      phase: "SecondHalf",
      home_score: 4,
      away_score: 2,
      player_ratings: { h1: 5.2 },
    });
    const settled = settleSnapshot(stale, {
      fixture: fixtureWith(reportWith(55, { h1: 8.4 })),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.player_ratings).toEqual({ h1: 8.4 });
  });

  /**
   * Given a snapshot marked unavailable (nothing measured it at the time) and a report that really
   *       measured the match at 50 % each
   * When the snapshot is settled
   * Then the possession reads 50/50 and is available: a measured even split is a measurement, and
   *   it is the same pair of numbers as the placeholder, so only the flag tells the two apart.
   */
  it("treats a measured 50/50 possession as a measurement", () => {
    const unavailable = snapshot({
      home_possession_pct: 50,
      away_possession_pct: 50,
      possession_available: false,
    });
    const settled = settleSnapshot(unavailable, {
      fixture: fixtureWith(reportWith(50)),
      finalized: true,
      spatialResult: null,
    });

    expect([settled.home_possession_pct, settled.away_possession_pct]).toEqual([50, 50]);
    expect(settled.possession_available).not.toBe(false);
  });

  /**
   * Given an unfinished snapshot that has not seen the whole match, with no stored result to
   *       contradict it, and one the engine played out to extra time
   * When each is settled
   * Then the first keeps its events (nothing better exists) and the second keeps its own.
   */
  it.each([
    ["SecondHalf", false],
    ["ExtraTimeEnd", true],
  ])("keeps the events of a %s snapshot (stored result: %s)", (phase, hasStored) => {
    const events = [goal("Home", 5, "h1")];
    const snap = snapshot({ phase, home_score: 4, away_score: 2, events });
    const settled = settleSnapshot(snap, {
      fixture: fixtureWith(hasStored ? storedFourTwo : null),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.events).toBe(events);
  });

  /**
   * Given a snapshot that was marked unavailable earlier (nothing had measured the match), and a
   *       later answer that carries the engine's measurement
   * When the snapshot is settled again
   * Then the possession is the measurement and is no longer marked unavailable.
   */
  it("lifts the unavailable mark when authoritative possession arrives", () => {
    const earlier = settleSnapshot(snapshot({ home_possession_pct: 50, away_possession_pct: 50 }), {
      fixture: fixtureWith(storedFourTwo),
      finalized: true,
      spatialResult: null,
    });
    expect(earlier.possession_available).toBe(false);

    const later = settleSnapshot(earlier, {
      fixture: fixtureWith(reportWith(36)),
      finalized: true,
      spatialResult: null,
    });

    expect([later.home_possession_pct, later.away_possession_pct]).toEqual([36, 64]);
    expect(later.possession_available).not.toBe(false);
  });

  /**
   * Given a finished match for which nothing recorded the possession: a pre-match snapshot, no
   *       simulation answer, a stored result without a report
   * When the snapshot is settled
   * Then the possession is marked unavailable instead of presenting the 50/50 placeholder.
   */
  it("marks the possession unavailable when nothing measured it", () => {
    const settled = settleSnapshot(snapshot({ home_possession_pct: 50, away_possession_pct: 50 }), {
      fixture: fixtureWith(storedFourTwo),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.possession_available).toBe(false);
  });

  /**
   * Given a match played on the classic live engine, whose finished snapshot measured its own
   *       possession
   * When the snapshot is settled
   * Then the possession is not marked unavailable.
   */
  it("trusts the possession of a snapshot the live engine finished", () => {
    const live = snapshot({
      phase: "Finished",
      home_score: 4,
      away_score: 2,
      home_possession_pct: 57,
      away_possession_pct: 43,
      events: [goal("Home", 5, "h1")],
    });
    const settled = settleSnapshot(live, {
      fixture: fixtureWith(storedFourTwo),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.possession_available).not.toBe(false);
    expect(settled.home_possession_pct).toBe(57);
  });

  /**
   * Given a managed match whose finish returned no events and whose stored report recorded a
   *       caution, a missed penalty, an own goal and two substitutions
   * When the snapshot is settled against the stored result
   * Then its events are the report's key moments (not just the scorers) and its substitutions are
   *      the report's, with the own goal naming the player who scored it.
   */
  it("reads the key moments and the substitutions from the stored report", () => {
    const stored = {
      ...storedFourTwo,
      report: {
        total_minutes: 90,
        home_stats: {
          possession_pct: 55,
          shots: 9,
          shots_on_target: 4,
          fouls: 7,
          corners: 3,
          yellow_cards: 1,
          red_cards: 0,
        },
        away_stats: {
          possession_pct: 45,
          shots: 6,
          shots_on_target: 2,
          fouls: 9,
          corners: 1,
          yellow_cards: 0,
          red_cards: 0,
        },
        events: [
          {
            minute: 70,
            event_type: "Substitution",
            side: "Home",
            player_id: "h9",
            secondary_player_id: "h1",
            own_goal_by: null,
          },
          {
            minute: 20,
            event_type: "PenaltyMiss",
            side: "Home",
            player_id: "h1",
            secondary_player_id: null,
            own_goal_by: null,
          },
          {
            minute: 33,
            event_type: "YellowCard",
            side: "Away",
            player_id: "a2",
            secondary_player_id: null,
            own_goal_by: null,
          },
          {
            minute: 40,
            event_type: "Goal",
            side: "Home",
            player_id: null,
            secondary_player_id: null,
            own_goal_by: "a3",
          },
        ],
      },
    } as unknown as NonNullable<FixtureData["result"]>;

    const settled = settleSnapshot(snapshot(), {
      fixture: fixtureWith(stored),
      finalized: true,
      spatialResult: { homeGoals: 4, awayGoals: 2, events: [] },
    });

    expect(settled.events.map((e) => [e.minute, e.event_type])).toEqual([
      [20, "PenaltyMiss"],
      [33, "YellowCard"],
      [40, "Goal"],
      [70, "Substitution"],
    ]);
    expect(settled.events[2].detail).toEqual({ OwnGoal: { by: "a3" } });
    expect(settled.substitutions).toEqual([
      { minute: 70, side: "Home", player_on_id: "h9", player_off_id: "h1" },
    ]);
  });

  /**
   * Given a match the classic engine played out whose snapshot already lists its substitution
   * When it is settled against a stored report
   * Then the snapshot's own substitutions are kept (it saw them all).
   */
  it("keeps the substitutions of a snapshot the engine played out", () => {
    const own = [{ minute: 60, side: "Home", player_off_id: "h1", player_on_id: "h2" }];
    const stored = {
      ...storedFourTwo,
      report: { total_minutes: 90, home_stats: {}, away_stats: {}, events: [] },
    } as unknown as NonNullable<FixtureData["result"]>;
    const settled = settleSnapshot(
      snapshot({ phase: "Finished", home_score: 4, away_score: 2, substitutions: own as never }),
      { fixture: fixtureWith(stored), finalized: true, spatialResult: null },
    );
    expect(settled.substitutions).toEqual(own);
  });
});
