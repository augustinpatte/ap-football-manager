import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import InteractionLauncher from "./InteractionLauncher";

// The service is the IPC boundary: the real launcher and dialog run against a mocked backend.
const service = vi.hoisted(() => ({
  getInteractionOffer: vi.fn(),
  commitInteraction: vi.fn(),
}));
vi.mock("../../services/interactionService", () => service);
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

describe("InteractionLauncher", () => {
  beforeEach(() => {
    service.getInteractionOffer.mockReset();
    service.commitInteraction.mockReset();
  });

  /**
   * Given a screen that must re-read once the manager has spoken
   * When he holds the occasion from the launcher
   * Then the screen is told, once the backend has answered and not before
   */
  it("tells its screen once the occasion has been held", async () => {
    service.getInteractionOffer.mockResolvedValue({
      kind: "teamMeeting",
      key: "meeting:1",
      available: true,
      unavailable: null,
      held: null,
      topics: [
        { id: "focus", variant: "", params: {}, options: ["encourage"], targetPlayerId: null },
      ],
      opponentName: "",
      score: null,
      audience: 16,
    });
    service.commitInteraction.mockResolvedValue({
      outcome: {
        key: "meeting:1",
        kind: "teamMeeting",
        skipped: false,
        alreadyHeld: false,
        positive: 1,
        neutral: 0,
        negative: 0,
        mood: "lifted",
        choices: [],
        matchEffect: null,
        reactions: [],
      },
      changed: true,
      game: {},
    });
    const onHeld = vi.fn();
    render(<InteractionLauncher target={{ kind: "teamMeeting" }} onHeld={onHeld} />);

    fireEvent.click(screen.getByRole("button", { name: "interaction.open.teamMeeting" }));
    fireEvent.click(await screen.findByLabelText(/focus\.encourage/));
    expect(onHeld).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "interaction.say" }));

    await waitFor(() => expect(onHeld).toHaveBeenCalledTimes(1));
  });
});
