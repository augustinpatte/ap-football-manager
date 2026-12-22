import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { useGameStore } from "../../store/gameStore";
import type { GameStateData } from "../../store/types";
import type { DigestEntry } from "./advanceRecap";
import DashboardSimulatingModal from "./DashboardSimulatingModal";

Element.prototype.scrollIntoView = vi.fn();

let announce: ((stamp: { career_token: number; state_revision: number }) => void) | null = null;
let announceFailure: (() => void) | null = null;

vi.mock("react-i18next", () => ({
  initReactI18next: { type: "3rdParty", init: () => undefined },
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "en" } }),
}));
vi.mock("../../services/sessionService", () => ({
  onAutoSaved: async (
    handler: (stamp: { career_token: number; state_revision: number }) => void,
  ) => {
    announce = handler;
    return () => {
      announce = null;
    };
  },
  onAutoSaveFailed: async (handler: () => void) => {
    announceFailure = handler;
    return () => {
      announceFailure = null;
    };
  },
}));

const ENTRY: DigestEntry = {
  date: "2026-06-02",
  recap: {
    advancedTo: "2026-06-02",
    matches: [],
    transfers: [],
    news: [],
    inbox: [],
    hasEvents: false,
    userTransferInWindow: false,
    userNewsInWindow: false,
  },
};

describe("DashboardSimulatingModal: Auto-Save feedback", () => {
  beforeEach(() => {
    announce = null;
    useGameStore.setState({
      gameState: { career_token: 1, state_revision: 4 } as GameStateData,
    });
  });

  /**
   * Given a day was advanced and the backend wrote the career automatically
   * When the recap shows "Done"
   * Then it says the day was saved automatically, because the SAVE button behind the dialog cannot.
   */
  it("says so when Auto-Save wrote the day that the recap reports", async () => {
    const { rerender } = render(
      <DashboardSimulatingModal digestEntries={[]} isDigestRunning onStop={vi.fn()} />,
    );
    await waitFor(() => expect(announce).not.toBeNull());
    await act(async () => announce?.({ career_token: 1, state_revision: 5 }));

    rerender(
      <DashboardSimulatingModal
        digestEntries={[ENTRY]}
        isDigestRunning={false}
        onDismiss={vi.fn()}
      />,
    );

    expect(screen.getByText("dashboard.savedAutomatically")).toBeInTheDocument();
  });

  /**
   * Given a checkpoint of the run was written and the final save then failed
   * When the recap shows "Done"
   * Then it does not claim a save: the file is behind what the checkpoint reported.
   */
  it("withdraws the claim when a later automatic save fails", async () => {
    const { rerender } = render(
      <DashboardSimulatingModal digestEntries={[]} isDigestRunning onStop={vi.fn()} />,
    );
    await waitFor(() => expect(announce).not.toBeNull());
    await waitFor(() => expect(announceFailure).not.toBeNull());
    await act(async () => announce?.({ career_token: 1, state_revision: 5 }));
    await act(async () => announceFailure?.());

    rerender(
      <DashboardSimulatingModal
        digestEntries={[ENTRY]}
        isDigestRunning={false}
        onDismiss={vi.fn()}
      />,
    );

    expect(screen.queryByText("dashboard.savedAutomatically")).not.toBeInTheDocument();
  });

  /** Given Auto-Save wrote nothing (off, or no day completed), then the recap claims no save. */
  it("claims nothing when no automatic save happened", async () => {
    render(
      <DashboardSimulatingModal
        digestEntries={[ENTRY]}
        isDigestRunning={false}
        onDismiss={vi.fn()}
      />,
    );
    await waitFor(() => expect(announce).not.toBeNull());

    expect(screen.queryByText("dashboard.savedAutomatically")).not.toBeInTheDocument();
  });
});
