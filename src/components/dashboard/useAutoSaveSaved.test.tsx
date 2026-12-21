import { act, render, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { useAutoSaveSaved } from "./useAutoSaveSaved";

let announce: (() => void) | null = null;

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("../../services/sessionService", () => ({
  onAutoSaved: async (handler: () => void) => {
    announce = handler;
    return () => {
      announce = null;
    };
  },
}));

function Probe({ onSaved }: { onSaved: () => void }) {
  useAutoSaveSaved(onSaved);
  return null;
}

describe("useAutoSaveSaved", () => {
  beforeEach(() => {
    announce = null;
  });

  /**
   * Given Auto-Save is on and the backend wrote the career after a completed day
   * When it announces the save
   * Then the screen is told once, so the SAVE button can say "Saved" for the player.
   */
  it("tells the screen when an automatic save has been written", async () => {
    const onSaved = vi.fn();
    render(<Probe onSaved={onSaved} />);
    await waitFor(() => expect(announce).not.toBeNull());

    await act(async () => announce?.());

    expect(onSaved).toHaveBeenCalledTimes(1);
  });

  /** Given the screen goes away, then it stops listening. */
  it("stops listening when it goes away", async () => {
    const view = render(<Probe onSaved={vi.fn()} />);
    await waitFor(() => expect(announce).not.toBeNull());
    view.unmount();
    await waitFor(() => expect(announce).toBeNull());
  });
});
