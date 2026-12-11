import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { getSeasonReview, getSeasonReviewSeasons } from "../../services/seasonReviewService";
import type { GameStateData } from "../../store/gameStore";
import SeasonReviewsCard from "./SeasonReviewsCard";

vi.mock("../../services/seasonReviewService", () => ({
  getSeasonReview: vi.fn(),
  getSeasonReviewSeasons: vi.fn(),
}));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "en" } }),
}));

const game = {
  teams: [],
  competitions: [],
  clock: { current_date: "2027-06-01" },
} as unknown as GameStateData;

describe("SeasonReviewsCard", () => {
  beforeEach(() => {
    vi.mocked(getSeasonReview).mockReset();
    vi.mocked(getSeasonReviewSeasons).mockReset();
  });

  /** Given no review yet, then the card says one is written when a season ends. */
  it("explains that there is nothing to reopen yet", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([]);
    render(<SeasonReviewsCard gameState={game} />);
    await waitFor(() => expect(screen.getByText("seasonReview.reopen.empty")).toBeInTheDocument());
  });

  /** Given reviews to reopen, then the unchosen picker reads as an instruction, not as a dash. */
  it("names the empty choice", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([{ season: 2026, clubName: "Bayern" }]);
    render(<SeasonReviewsCard gameState={game} />);
    const select = await screen.findByRole("combobox", { name: "seasonReview.reopen.select" });
    fireEvent.click(select);
    expect(
      await screen.findByRole("option", { name: "seasonReview.reopen.choose" }),
    ).toBeInTheDocument();
  });

  /** Given reviews of two seasons, when one is chosen, then that season's review is asked for (reading advances nothing). */
  it("reopens the chosen season", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([
      { season: 2027, clubName: "Bayern" },
      { season: 2026, clubName: "Bayern" },
    ]);
    vi.mocked(getSeasonReview).mockResolvedValue(null);
    render(<SeasonReviewsCard gameState={game} />);
    const select = await screen.findByRole("combobox", { name: "seasonReview.reopen.select" });
    fireEvent.click(select);
    fireEvent.click(await screen.findByRole("option", { name: "2026 — Bayern" }));
    await waitFor(() => expect(getSeasonReview).toHaveBeenCalledWith(2026));
  });
});
