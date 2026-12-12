import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { getSeasonReview, type SeasonReview } from "../../services/seasonReviewService";
import type { GameStateData } from "../../store/gameStore";
import SeasonReviewPanel from "./SeasonReviewPanel";

vi.mock("../../services/seasonReviewService", () => ({ getSeasonReview: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "en" } }),
}));

const game = { teams: [], competitions: [] } as unknown as GameStateData;

describe("SeasonReviewPanel", () => {
  // Braces: a value returned from beforeEach is run as the test's teardown.
  beforeEach(() => {
    vi.mocked(getSeasonReview).mockReset();
  });

  /** Given a season with no review, then it says none was kept and reconstructs nothing. */
  it("says an unreviewed season has no review", async () => {
    vi.mocked(getSeasonReview).mockResolvedValue(null);
    render(<SeasonReviewPanel season={2020} gameState={game} />);
    expect(screen.getByRole("status")).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByRole("note")).toHaveTextContent("seasonReview.notRecorded"),
    );
  });

  /** Given a failing backend, then the failure is announced. */
  it("announces a failure", async () => {
    // A rejection made at call time, not eagerly when the mock is set up.
    vi.mocked(getSeasonReview).mockImplementation(() => Promise.reject(new Error("x")));
    render(<SeasonReviewPanel season={2021} gameState={game} />);
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("seasonReview.failed");
  });

  /** Given a recorded review, then it can be copied and saved from the panel. */
  it("offers the review's export", async () => {
    vi.mocked(getSeasonReview).mockResolvedValue({
      season: 2021,
      clubName: "Bayern",
      league: null,
      competitions: [],
      objectives: [],
      leaderScope: "clubCompetitive",
      leaderMatches: 0,
      leaderFrom: null,
      topScorer: null,
      assistLeader: null,
      bestRated: null,
      academyBreakthrough: null,
      mostImproved: null,
      largestWin: null,
      milestones: [],
      transfers: null,
      finances: null,
      squad: { arrived: 0, left: 0, promotedFromAcademy: 0 },
      previous: null,
      unavailable: [],
      compacted: [],
      partialTenure: false,
      managerFrom: null,
      startedOn: "2020-08-01",
      endedOn: "2021-05-30",
      sealed: true,
    } as unknown as SeasonReview);
    render(<SeasonReviewPanel season={2021} gameState={game} />);
    expect(await screen.findByRole("button", { name: "export.saveCsv" })).toBeInTheDocument();
  });
});
