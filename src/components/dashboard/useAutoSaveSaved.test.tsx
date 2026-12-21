import { act, render, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { SavedStamp } from "../../services/sessionService";
import { useGameStore } from "../../store/gameStore";
import type { GameStateData } from "../../store/types";
import { useAutoSaveSaved } from "./useAutoSaveSaved";

let announce: ((stamp: SavedStamp) => void) | null = null;

vi.mock("../../services/sessionService", () => ({
  onAutoSaved: async (handler: (stamp: SavedStamp) => void) => {
    announce = handler;
    return () => {
      announce = null;
    };
  },
}));

function Probe({ onSaved }: { onSaved: (stamp: SavedStamp) => void }) {
  useAutoSaveSaved(onSaved);
  return null;
}

/** The screen shows career `career` at `revision`. */
function showing(career: number, revision: number) {
  useGameStore.setState({
    gameState: { career_token: career, state_revision: revision } as GameStateData,
  });
}

describe("useAutoSaveSaved", () => {
  beforeEach(() => {
    announce = null;
    useGameStore.setState({ gameState: null });
  });

  /**
   * Given Auto-Save is on and the backend wrote the career after a completed day
   * When it announces the save and the file holds what the screen shows
   * Then the screen is told once, so the SAVE button can say "Saved" for the player.
   */
  it("tells the screen when an automatic save has been written", async () => {
    showing(3, 10);
    const onSaved = vi.fn();
    render(<Probe onSaved={onSaved} />);
    await waitFor(() => expect(announce).not.toBeNull());

    await act(async () => announce?.({ career_token: 3, state_revision: 10 }));

    expect(onSaved).toHaveBeenCalledTimes(1);
    expect(onSaved).toHaveBeenCalledWith({ career_token: 3, state_revision: 10 });
  });

  /**
   * Given the player changed something after the save was written (the screen is at revision 11)
   * When the save's announcement arrives late
   * Then it is not reported: a later unsaved change is never shown as saved.
   */
  it("drops a save older than what the screen shows", async () => {
    showing(3, 11);
    const onSaved = vi.fn();
    render(<Probe onSaved={onSaved} />);
    await waitFor(() => expect(announce).not.toBeNull());

    await act(async () => announce?.({ career_token: 3, state_revision: 10 }));

    expect(onSaved).not.toHaveBeenCalled();
  });

  /**
   * Given the player left the career the save belongs to for another one
   * When the save's announcement arrives
   * Then it is dropped, whatever the revisions say.
   */
  it("drops a save for another career", async () => {
    showing(4, 1);
    const onSaved = vi.fn();
    render(<Probe onSaved={onSaved} />);
    await waitFor(() => expect(announce).not.toBeNull());

    await act(async () => announce?.({ career_token: 3, state_revision: 99 }));

    expect(onSaved).not.toHaveBeenCalled();
  });

  /**
   * Given the event reaches the screen before the answer to the command that caused it
   * (the screen is still at revision 9, the file already at 10)
   * When it arrives
   * Then it counts: the file holds everything shown, and the early event is not thrown away.
   */
  it("keeps an event that arrives before the command's answer", async () => {
    showing(3, 9);
    const onSaved = vi.fn();
    render(<Probe onSaved={onSaved} />);
    await waitFor(() => expect(announce).not.toBeNull());

    await act(async () => announce?.({ career_token: 3, state_revision: 10 }));

    expect(onSaved).toHaveBeenCalledTimes(1);
  });

  /** Given no career on screen, then nothing is announced. */
  it("says nothing when no career is shown", async () => {
    const onSaved = vi.fn();
    render(<Probe onSaved={onSaved} />);
    await waitFor(() => expect(announce).not.toBeNull());

    await act(async () => announce?.({ career_token: 3, state_revision: 10 }));

    expect(onSaved).not.toHaveBeenCalled();
  });

  /** Given the screen goes away, then it stops listening. */
  it("stops listening when it goes away", async () => {
    const view = render(<Probe onSaved={vi.fn()} />);
    await waitFor(() => expect(announce).not.toBeNull());
    view.unmount();
    await waitFor(() => expect(announce).toBeNull());
  });
});
