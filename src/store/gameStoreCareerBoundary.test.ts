import { beforeEach, describe, expect, it } from "vitest";

import { useGameStore } from "./gameStore";
import type { GameStateData, MessageData } from "./types";

/**
 * The smallest game the store can derive a session from. `cash` tells which snapshot is shown;
 * `messageIds` tells which inbox is shown.
 */
function snapshot(
  careerToken: number | undefined,
  revision: number | undefined,
  cash: number,
  messageIds: string[] = [],
): GameStateData {
  return {
    career_token: careerToken,
    state_revision: revision,
    clock: { current_date: "2026-08-01", start_date: "2026-08-01" },
    manager: { team_id: "team1", nationality: "GB" },
    teams: [{ id: "team1", name: "Club", finance: cash, nationality: "GB" }],
    players: [],
    staff: [],
    messages: messageIds.map((id) => message(id)),
    news: [],
  } as unknown as GameStateData;
}

function message(id: string): MessageData {
  return { id, read: false, date: "2026-07-01" } as unknown as MessageData;
}

const state = () => useGameStore.getState();
const shownCash = () => state().gameState?.teams[0]?.finance;
const shownMessageIds = () => state().gameState?.messages.map((m) => m.id);

describe("the game store at a career boundary", () => {
  beforeEach(() => {
    useGameStore.setState({
      gameState: null,
      sessionState: null,
      hasActiveGame: false,
      careerEpoch: 0,
      closedCareerToken: null,
    });
  });

  /**
   * Given the screen shows career 4 and the player leaves it (the store is cleared)
   * When a slow answer for that same career arrives afterwards
   * Then the store stays empty: a closed career is never brought back by a late response
   */
  it("does_not_resurrect_a_career_from_a_late_answer_after_the_store_was_cleared", () => {
    state().setGameActive(true, "Manager");
    state().setGameState(snapshot(4, 7, 700));
    state().clearGame();

    state().setGameState(snapshot(4, 8, 800));

    expect(state().gameState).toBeNull();
    expect(state().sessionState).toBeNull();
    expect(state().hasActiveGame).toBe(false);
  });

  /**
   * Given a late answer of a cleared career was refused
   * When a new career (a higher token) is installed, and then a save of the same career is reloaded
   *      (the backend gives every installed career a new, higher token)
   * Then both are accepted: only the closed career's own answers are refused
   */
  it("accepts_the_next_career_after_a_cleared_one", () => {
    state().setGameState(snapshot(4, 7, 700));
    state().clearGame();
    state().setGameState(snapshot(4, 9, 900));

    state().setGameState(snapshot(5, 1, 100));

    expect(shownCash()).toBe(100);
    expect(state().gameState?.career_token).toBe(5);
  });

  /**
   * Given a screen that never saw a stamped career (a fixture, an older backend)
   * When it is cleared and an unstamped answer arrives
   * Then it is accepted: with no ordering information nothing can be refused
   */
  it("accepts_an_unstamped_answer_after_an_unstamped_career_was_cleared", () => {
    state().setGameState(snapshot(undefined, undefined, 1));
    state().clearGame();

    state().setGameState(snapshot(undefined, undefined, 2));

    expect(shownCash()).toBe(2);
  });

  /**
   * Given the player is in career 5 whose inbox shows messages a and b
   * When an inbox-only answer asked in the earlier career 4 arrives late
   * Then the inbox of career 5 is untouched: a partial answer obeys the same career guarantee
   *      as a whole game
   */
  it("drops_an_inbox_answer_asked_in_an_earlier_career", () => {
    state().setGameState(snapshot(5, 1, 100, ["a", "b"]));

    state().setMessages([message("old-career-mail")], 4);

    expect(shownMessageIds()).toEqual(["a", "b"]);
  });

  /**
   * Given the store was cleared after an inbox request was sent
   * When its answer arrives
   * Then nothing is patched in and no game appears
   */
  it("drops_an_inbox_answer_that_arrives_after_the_store_was_cleared", () => {
    state().setGameState(snapshot(4, 1, 100, ["a"]));
    state().clearGame();

    state().setMessages([message("a"), message("late")], 4);

    expect(state().gameState).toBeNull();
  });

  /**
   * Given an inbox answer asked in the career now shown
   * When it arrives
   * Then it patches the inbox (and an answer that names no career is accepted as before)
   */
  it("applies_an_inbox_answer_asked_in_the_career_shown", () => {
    state().setGameState(snapshot(4, 1, 100, ["a"]));

    state().setMessages([message("a"), message("b")], 4);
    expect(shownMessageIds()).toEqual(["a", "b"]);

    state().setMessages([message("c")]);
    expect(shownMessageIds()).toEqual(["c"]);
  });

  /**
   * Given an inbox answer for a career that was replaced by one with no stamp (a fixture)
   * When it arrives
   * Then it is applied: without a stamp on either side there is nothing to compare
   */
  it("applies_an_inbox_answer_when_the_shown_career_carries_no_stamp", () => {
    state().setGameState(snapshot(undefined, undefined, 1, ["a"]));

    state().setMessages([message("z")], 4);

    expect(shownMessageIds()).toEqual(["z"]);
  });
});
