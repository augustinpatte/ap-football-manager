import { describe, expect, it } from "vitest";

import { emptyOf, handlersForState, isRead, readHarnessState } from "./harnessState";

const handlers = {
  get_settings: () => ({ theme: "light" }),
  get_squad: () => [{ id: "p1" }],
  get_finance_snapshot: () => ({ cash: 5, label: "x", open: true, rows: [1, 2], none: null }),
  sign_player: () => "signed",
};

describe("the page harness states", () => {
  /**
   * Given a URL asking for a state
   * When it is read
   * Then a known state is used and anything else is the populated screen.
   */
  it("reads ?state= and falls back to populated", () => {
    expect(readHarnessState("?state=loading")).toBe("loading");
    expect(readHarnessState("?state=nonsense")).toBe("populated");
    expect(readHarnessState("")).toBe("populated");
  });

  it("knows reads from actions by their command prefix", () => {
    expect(["get_squad", "list_x", "search_y"].every(isRead)).toBe(true);
    expect(["sign_player", "set_tactics"].some(isRead)).toBe(false);
  });

  /**
   * Given an answer with lists, numbers, text, flags and nulls
   * When its empty version is made
   * Then every key stays and holds nothing, so a screen reads a well-shaped empty answer.
   */
  it("keeps the shape of an answer and empties what is in it", () => {
    expect(emptyOf({ cash: 5, label: "x", open: true, rows: [1, 2], none: null })).toEqual({
      cash: 0,
      label: "",
      open: false,
      rows: [],
      none: null,
    });
  });

  /**
   * Given the fixture's handlers
   * When the backend is `empty`, `failed` or `actionFailed`
   * Then reads answer empty or reject, actions are untouched or reject, and the shell's own
   *      state (settings) is never emptied.
   */
  it("answers each state the way that backend would", async () => {
    const empty = handlersForState(handlers, "empty");
    expect(empty.get_squad({})).toEqual([]);
    expect(empty.get_settings({})).toEqual({ theme: "light" });
    expect(empty.sign_player({})).toBe("signed");

    await expect(
      handlersForState(handlers, "failed").get_squad({}) as Promise<unknown>,
    ).rejects.toThrow(/could not be read/);
    const actionFailed = handlersForState(handlers, "actionFailed");
    expect(actionFailed.get_squad({})).toEqual([{ id: "p1" }]);
    expect(() => actionFailed.sign_player({})).toThrow(/failed/);
  });

  /**
   * Given a backend that has not answered
   * When a read is made
   * Then it never settles, which is what a loading screen must be shown against.
   */
  it("never settles a read while loading", async () => {
    const pending = handlersForState(handlers, "loading").get_squad({}) as Promise<unknown>;
    let settled = false;
    void pending.then(() => {
      settled = true;
    });
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(settled).toBe(false);
  });
});
