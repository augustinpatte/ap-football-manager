import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  getSeasonReview,
  getSeasonReviewSeasons,
  type SeasonReviewListing,
} from "../../services/seasonReviewService";
import type { GameStateData } from "../../store/gameStore";
import SeasonReviewsCard from "./SeasonReviewsCard";

vi.mock("../../services/seasonReviewService", () => ({
  getSeasonReview: vi.fn(),
  getSeasonReviewSeasons: vi.fn(),
}));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: Record<string, string | number>) =>
      options ? `${key}|${Object.values(options).join("|")}` : key,
    i18n: { language: "en" },
  }),
}));

const stateOf = (teamId: string | null, date = "2027-06-01") =>
  ({
    teams: [],
    competitions: [],
    manager: { team_id: teamId },
    clock: { current_date: date },
  }) as unknown as GameStateData;

const listing = (
  season: number,
  clubId: string,
  clubName: string,
  partialTenure = false,
): SeasonReviewListing => ({
  season,
  clubId,
  clubName,
  managerName: "A B",
  partialTenure,
  sealed: true,
});

const label = (name: string) => screen.findByRole("combobox", { name });

describe("SeasonReviewsCard", () => {
  beforeEach(() => {
    vi.mocked(getSeasonReview).mockReset().mockResolvedValue(null);
    vi.mocked(getSeasonReviewSeasons).mockReset();
  });

  /** Given no review yet, then the card says one is written when a season ends. */
  it("explains that there is nothing to reopen yet", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([]);
    render(<SeasonReviewsCard gameState={stateOf("bay")} />);
    await waitFor(() => expect(screen.getByText("seasonReview.reopen.empty")).toBeInTheDocument());
  });

  /** Given reviews to reopen, then the unchosen picker reads as an instruction, not as a dash. */
  it("names the empty choice", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([listing(2026, "bay", "Bayern")]);
    render(<SeasonReviewsCard gameState={stateOf("bay")} />);
    fireEvent.click(await label("seasonReview.reopen.select"));
    expect(
      await screen.findByRole("option", { name: "seasonReview.reopen.choose" }),
    ).toBeInTheDocument();
  });

  /** Given reviews of two seasons, when one is chosen, then that club-season's review is asked for. */
  it("reopens the chosen club-season", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([
      listing(2027, "bay", "Bayern"),
      listing(2026, "bay", "Bayern"),
    ]);
    render(<SeasonReviewsCard gameState={stateOf("bay")} />);
    fireEvent.click(await label("seasonReview.reopen.select"));
    fireEvent.click(
      await screen.findByRole("option", { name: "seasonReview.reopen.option|2026|Bayern" }),
    );
    await waitFor(() => expect(getSeasonReview).toHaveBeenCalledWith(2026, "bay"));
  });

  /** Given a manager now at one club who managed another, then the current club's reviews are listed
   *  first, the former club is one choice away, and its review is asked for by its own club. */
  it("keeps the former club's reviews reachable", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([
      listing(2028, "lin", "Lincoln"),
      listing(2027, "bay", "Bayern", true),
    ]);
    render(<SeasonReviewsCard gameState={stateOf("lin")} />);
    fireEvent.click(await label("seasonReview.reopen.select"));
    expect(
      await screen.findByRole("option", { name: "seasonReview.reopen.option|2028|Lincoln" }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /Bayern/ })).not.toBeInTheDocument();
    fireEvent.mouseDown(document.body);

    fireEvent.click(await label("seasonReview.reopen.club"));
    fireEvent.click(await screen.findByRole("option", { name: "Bayern" }));
    fireEvent.click(await label("seasonReview.reopen.select"));
    fireEvent.click(
      await screen.findByRole("option", { name: "seasonReview.reopen.optionPartial|2027|Bayern" }),
    );
    await waitFor(() => expect(getSeasonReview).toHaveBeenCalledWith(2027, "bay"));
  });

  /** Given the same year at two clubs, then both are listed and told apart. */
  it("tells two clubs' seasons of the same year apart", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([
      listing(2027, "lin", "Lincoln"),
      listing(2027, "bay", "Bayern", true),
    ]);
    render(<SeasonReviewsCard gameState={stateOf(null)} />);
    fireEvent.click(await label("seasonReview.reopen.select"));
    expect(await screen.findAllByRole("option", { name: /2027/ })).toHaveLength(2);
  });

  /** Given a manager with no club, then every review of the career is still listed. */
  it("lists the whole career while the manager is unemployed", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([
      listing(2028, "lin", "Lincoln"),
      listing(2026, "bay", "Bayern"),
    ]);
    render(<SeasonReviewsCard gameState={stateOf(null)} />);
    fireEvent.click(await label("seasonReview.reopen.select"));
    expect(
      await screen.findAllByRole("option", { name: /seasonReview\.reopen\.option/ }),
    ).toHaveLength(2);
  });

  /** Given a review chosen and then a new club and a new list, then a choice the list no longer
   *  holds is dropped and nothing of the old club paints. */
  it("drops a choice the refreshed list no longer holds", async () => {
    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([listing(2026, "bay", "Bayern")]);
    const { rerender } = render(<SeasonReviewsCard gameState={stateOf("bay")} />);
    fireEvent.click(await label("seasonReview.reopen.select"));
    fireEvent.click(
      await screen.findByRole("option", { name: "seasonReview.reopen.option|2026|Bayern" }),
    );
    await waitFor(() => expect(getSeasonReview).toHaveBeenCalledWith(2026, "bay"));

    vi.mocked(getSeasonReviewSeasons).mockResolvedValue([listing(2026, "other", "Other FC")]);
    rerender(<SeasonReviewsCard gameState={stateOf("other", "2027-07-01")} />);
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "seasonReview.reopen.select" })).toHaveValue(""),
    );
    expect(screen.queryByText("seasonReview.notRecorded")).not.toBeInTheDocument();
  });
});
