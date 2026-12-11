import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { getSeasonReview } from "../../services/seasonReviewService";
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
});
