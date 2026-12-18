import { beforeEach, describe, expect, it, vi } from "vitest";
import type { GameStateData, MessageData } from "./types";

const saveGameMock = vi.fn();
vi.mock("../services/sessionService", () => ({ saveGame: () => saveGameMock() }));

import { useGameStore } from "./gameStore";

const stateAt = (career_token: number, state_revision: number): GameStateData =>
  ({
    career_token,
    state_revision,
    clock: { current_date: "2026-07-10T12:00:00Z", start_date: "2026-07-01T12:00:00Z" },
    manager: { id: "m1", team_id: "t1", nationality: "England" },
    teams: [],
    players: [],
    staff: [],
    messages: [],
    news: [],
    fixtures: [],
    leagues: [],
  }) as unknown as GameStateData;

/** A save the test finishes by hand, so a later write can land while the file is "being written". */
function deferredSave() {
  let finish!: (stamp: { career_token: number; state_revision: number }) => void;
  let refuse!: (reason: unknown) => void;
  saveGameMock.mockReturnValueOnce(
    new Promise((resolve, reject) => {
      finish = resolve;
      refuse = reject;
    }),
  );
  return { finish, refuse };
}

describe("saveCareer: what a successful save may call saved", () => {
  beforeEach(() => {
    saveGameMock.mockReset();
    // A fresh store: clearGame remembers the closed career's token, and these tests reuse tokens.
    useGameStore.setState({
      gameState: null,
      sessionState: null,
      isDirty: false,
      closedCareerToken: null,
      messageEditSeq: 0,
    });
  });

  /**
   * Given revision 10 is on screen and a save of it is being written,
   * When revision 11 reaches the screen before the save is acknowledged,
   * Then the save is not called complete: the screen still holds a change the file does not.
   */
  it("keeps a later revision dirty when an earlier snapshot is acknowledged", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    const save = deferredSave();
    const saving = useGameStore.getState().saveCareer();

    useGameStore.getState().setGameState(stateAt(1, 11));
    save.finish({ career_token: 1, state_revision: 10 });

    await expect(saving).resolves.toBe(false);
    expect(useGameStore.getState().gameState?.state_revision).toBe(11);
    expect(useGameStore.getState().isDirty).toBe(true);
  });

  /** Given nothing changes while the save is written, Then the screen is clean and says so. */
  it("is clean when the file holds what the screen shows", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    const save = deferredSave();
    const saving = useGameStore.getState().saveCareer();
    save.finish({ career_token: 1, state_revision: 10 });

    await expect(saving).resolves.toBe(true);
    expect(useGameStore.getState().isDirty).toBe(false);
  });

  /**
   * Given the backend moved on after the snapshot but its answer has not reached the screen yet,
   * When the save resolves and the answer then arrives,
   * Then the screen is dirty again: the answer is a change the file does not hold.
   */
  it("is dirty again when the answer for a later revision arrives after the save", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    const save = deferredSave();
    const saving = useGameStore.getState().saveCareer();
    save.finish({ career_token: 1, state_revision: 10 });
    await saving;

    useGameStore.getState().setGameState(stateAt(1, 11));

    expect(useGameStore.getState().isDirty).toBe(true);
  });

  /**
   * Given an inbox edit (a patch that carries no revision) lands while the save is written,
   * Then the save is not called complete, whatever revision the screen still shows.
   */
  it("keeps a message edit made during the save dirty", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    const save = deferredSave();
    const saving = useGameStore.getState().saveCareer();

    useGameStore.getState().setMessages([{ id: "a" } as unknown as MessageData], 1);
    save.finish({ career_token: 1, state_revision: 10 });

    await expect(saving).resolves.toBe(false);
    expect(useGameStore.getState().isDirty).toBe(true);
  });

  /** Given an inbox edit before the save started, Then it is part of the save and the screen is clean. */
  it("is clean after a message edit that was made before the save", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    useGameStore.getState().setMessages([{ id: "a" } as unknown as MessageData], 1);
    const save = deferredSave();
    const saving = useGameStore.getState().saveCareer();
    save.finish({ career_token: 1, state_revision: 10 });

    await expect(saving).resolves.toBe(true);
    expect(useGameStore.getState().isDirty).toBe(false);
  });

  /**
   * Given a save of career 1 is acknowledged after career 2 replaced it on screen,
   * Then career 2 is not marked saved by it.
   */
  it("does not let another career's save mark this career clean", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    const save = deferredSave();
    const saving = useGameStore.getState().saveCareer();

    useGameStore.getState().clearGame();
    useGameStore.getState().setGameState(stateAt(2, 3));
    save.finish({ career_token: 1, state_revision: 10 });

    await expect(saving).resolves.toBe(false);
    expect(useGameStore.getState().gameState?.career_token).toBe(2);
    expect(useGameStore.getState().isDirty).toBe(true);
  });

  /** Given the backend refuses the save, Then nothing is marked saved and the refusal is the caller's. */
  it("changes nothing when the save is refused", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    const save = deferredSave();
    const saving = useGameStore.getState().saveCareer();
    save.refuse("be.error.liveMatch.inProgress");

    await expect(saving).rejects.toBe("be.error.liveMatch.inProgress");
    expect(useGameStore.getState().isDirty).toBe(true);
  });

  /**
   * Given the screen is at revision 11 and a save of revision 11 is acknowledged,
   * When an older save (revision 10, started earlier) is acknowledged late,
   * Then the late one does not call the screen saved: it is not what is shown, and the screen is
   *      dirty again because the newer state is not in the file it wrote.
   */
  it("does not let a late acknowledgement of an older save call a newer screen saved", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    const first = deferredSave();
    const firstSaving = useGameStore.getState().saveCareer();
    useGameStore.getState().setGameState(stateAt(1, 11));
    const second = deferredSave();
    const secondSaving = useGameStore.getState().saveCareer();

    second.finish({ career_token: 1, state_revision: 11 });
    await expect(secondSaving).resolves.toBe(true);
    expect(useGameStore.getState().isDirty).toBe(false);

    useGameStore.getState().setGameState(stateAt(1, 12));
    first.finish({ career_token: 1, state_revision: 10 });
    await expect(firstSaving).resolves.toBe(false);
    expect(useGameStore.getState().isDirty).toBe(true);
  });

  /** Given the career is left while the file is written, Then nothing on screen is left unsaved. */
  it("calls a left career saved: there is nothing on screen to lose", async () => {
    useGameStore.getState().setGameState(stateAt(1, 10));
    const save = deferredSave();
    const saving = useGameStore.getState().saveCareer();
    useGameStore.getState().clearGame();
    save.finish({ career_token: 1, state_revision: 10 });

    await expect(saving).resolves.toBe(true);
    expect(useGameStore.getState().isDirty).toBe(false);
  });
});
