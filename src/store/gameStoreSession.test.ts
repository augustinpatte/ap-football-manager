import { beforeEach, describe, expect, it } from "vitest";

import { useGameStore } from "./gameStore";
import type { GameStateData, LeagueData } from "./types";

function competition(id: string, kind: string, participants: string[]): LeagueData {
  return {
    id,
    name: id,
    kind,
    season: 2026,
    participant_ids: participants,
    standings: [],
    fixtures: [],
  } as unknown as LeagueData;
}

function game(competitions: LeagueData[]): GameStateData {
  return {
    clock: { current_date: "2026-08-01", start_date: "2026-08-01" },
    manager: { team_id: "team1", nationality: "GB" },
    teams: [{ id: "team1", name: "Club", nationality: "GB" }],
    players: [],
    staff: [],
    messages: [],
    news: [],
    competitions,
  } as unknown as GameStateData;
}

describe("the competition the session shows as the manager's own", () => {
  beforeEach(() => {
    useGameStore.setState({ gameState: null, sessionState: null, closedCareerToken: null });
  });

  /**
   * Given a freshly built FM24 career lists the cups and the continental competition before the
   *       domestic league (the order a save is created in; a reload lists the league first)
   * When the store derives the session from that game
   * Then the manager's competition is the domestic league, as the backend's own rule picks it
   *      (`Game::user_competition`): a cup has no table, and the standings widget showed one
   */
  it("prefers_the_domestic_league_whatever_order_the_competitions_are_listed_in", () => {
    useGameStore
      .getState()
      .setGameState(
        game([
          competition("cup", "Cup", ["team1", "other"]),
          competition("europe", "ContinentalClub", ["team1", "other"]),
          competition("league", "League", ["team1", "other"]),
        ]),
      );

    expect(useGameStore.getState().sessionState?.user_competition?.competition_id).toBe("league");
  });

  /**
   * Given a club that plays cup football only (a real state, not an error)
   * When the session is derived
   * Then the cup is its competition: the preference never leaves a club without one
   */
  it("falls_back_to_the_first_competition_the_club_takes_part_in", () => {
    useGameStore
      .getState()
      .setGameState(
        game([
          competition("league", "League", ["someone-else"]),
          competition("cup", "Cup", ["team1", "other"]),
        ]),
      );

    expect(useGameStore.getState().sessionState?.user_competition?.competition_id).toBe("cup");
  });

  /**
   * Given a league the club does not play in and one it does
   * When the session is derived
   * Then it is the one the club plays in, not the first league listed
   */
  it("picks_the_league_the_club_plays_in", () => {
    useGameStore
      .getState()
      .setGameState(
        game([
          competition("foreign", "League", ["someone-else"]),
          competition("home", "League", ["team1", "other"]),
        ]),
      );

    expect(useGameStore.getState().sessionState?.user_competition?.competition_id).toBe("home");
  });
});
