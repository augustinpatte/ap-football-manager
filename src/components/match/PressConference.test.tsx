import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameStateData } from "../../store/gameStore";
import PressConference from "./PressConference";
import type { MatchSnapshot } from "./types";

const service = vi.hoisted(() => ({
  getInteractionOffer: vi.fn(),
  commitInteraction: vi.fn(),
}));
vi.mock("../../services/interactionService", () => service);
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: Record<string, unknown>) =>
      options && Object.keys(options).length > 0 ? `${key} ${JSON.stringify(options)}` : key,
  }),
}));

const snapshot = {
  home_team: { id: "home1", name: "Home FC", players: [] },
  away_team: { id: "away1", name: "Away FC", players: [] },
} as unknown as MatchSnapshot;

describe("PressConference", () => {
  beforeEach(() => {
    service.getInteractionOffer.mockReset();
    service.commitInteraction.mockReset();
  });

  /**
   * Given the match that was just played
   * When the press screen opens
   * Then it asks the backend for the conference of exactly that fixture, and sends nothing until
   *      the manager answers.
   */
  it("asks the backend for the conference of the match played", async () => {
    service.getInteractionOffer.mockResolvedValue({
      kind: "postMatchPress",
      key: "k",
      available: true,
      unavailable: null,
      held: null,
      topics: [
        {
          id: "result",
          variant: "win",
          params: { userScore: "4", oppScore: "2", oppName: "Away FC" },
          options: ["humble", "confident", "deflect"],
          targetPlayerId: null,
        },
      ],
      opponentName: "Away FC",
      score: [4, 2],
      audience: 16,
    });
    render(
      <PressConference
        snapshot={snapshot}
        gameState={{} as GameStateData}
        userSide="Home"
        fixture={{ competitionId: "league1", fixtureId: "fix1" }}
        onFinish={vi.fn()}
      />,
    );

    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    expect(service.getInteractionOffer).toHaveBeenCalledWith({
      kind: "postMatchPress",
      competitionId: "league1",
      fixtureId: "fix1",
    });
    expect(service.commitInteraction).not.toHaveBeenCalled();
  });

  /**
   * Given the conference is closed without answering
   * Then the screen moves on, and nothing was committed: leaving costs nothing.
   */
  it("moves on when closed without answering, committing nothing", async () => {
    service.getInteractionOffer.mockResolvedValue({
      kind: "postMatchPress",
      key: "k",
      available: false,
      unavailable: { key: "alreadyHeld", days: null },
      held: null,
      topics: [],
      opponentName: "",
      score: null,
      audience: 0,
    });
    const onFinish = vi.fn();
    render(
      <PressConference
        snapshot={snapshot}
        gameState={{} as GameStateData}
        userSide="Home"
        fixture={{ competitionId: "league1", fixtureId: "fix1" }}
        onFinish={onFinish}
      />,
    );
    (await screen.findAllByRole("button", { name: "common.close" }))[0].click();

    expect(onFinish).toHaveBeenCalled();
    expect(service.commitInteraction).not.toHaveBeenCalled();
  });
});
