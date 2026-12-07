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
   * Given a live-played snapshot that already has the engine's marks and a stored report with others
   * When the snapshot is settled
   * Then the live marks are kept: the snapshot of the match that was played is authoritative.
   */
  it("keeps the marks of a snapshot that already has them", () => {
    const live = snapshot({ phase: "Finished", player_ratings: { h1: 7.7 } });
    const settled = settleSnapshot(live, {
      fixture: fixtureWith(reportWith(55, { h1: 6.0 })),
      finalized: true,
      spatialResult: null,
    });

    expect(settled.player_ratings).toEqual({ h1: 7.7 });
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
});
