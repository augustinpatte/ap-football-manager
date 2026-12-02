import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameStateData } from "../../store/gameStore";
import { createSeasonContext } from "../../test-utils/factories";
import NewsTab from "./NewsTab";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "en" } }),
}));
vi.mock("../season/AwardsCeremonyScreen", () => ({ default: () => null }));
vi.mock("../../utils/backendI18n", () => ({ resolveNewsArticle: (article: unknown) => article }));

const article = {
  id: "news-1",
  headline: "Kept from the last read",
  body: "body",
  source: "OpenFoot Times",
  date: "2026-08-01",
  category: "LeagueRoundup",
  team_ids: [],
  player_ids: [],
  match_score: null,
  read: false,
};

function gameWithNews(): GameStateData {
  return {
    season_context: createSeasonContext(),
    clock: { current_date: "2026-08-01T00:00:00Z", start_date: "2026-07-01T00:00:00Z" },
    teams: [],
    news: [article],
    league: null,
  } as unknown as GameStateData;
}

describe("NewsTab when the feed cannot be refreshed", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.spyOn(console, "error").mockImplementation(() => {});
  });

  /**
   * Given a news screen whose feed read fails but whose game state still holds articles
   * When the screen renders
   * Then the last articles stay on screen and a notice says the refresh failed.
   */
  it("keeps the last articles and says the refresh failed", async () => {
    vi.mocked(invoke).mockRejectedValue(new Error("offline"));

    render(<NewsTab gameState={gameWithNews()} onSelectTeam={vi.fn()} />);

    expect(await screen.findByRole("alert")).toHaveTextContent("errors.refreshFailedTitle");
    expect(screen.getByText("Kept from the last read")).toBeInTheDocument();
  });

  /**
   * Given the notice is showing
   * When the player retries and the feed now answers
   * Then the feed is read again and the notice goes away.
   */
  it("reads the feed again on retry and clears the notice when it answers", async () => {
    vi.mocked(invoke).mockRejectedValueOnce(new Error("offline"));
    vi.mocked(invoke).mockResolvedValue({ articles: [article], team_names: {}, league_name: null });

    render(<NewsTab gameState={gameWithNews()} onSelectTeam={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: "errors.refreshFailedRetry" }));

    await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
    expect(vi.mocked(invoke)).toHaveBeenCalledTimes(2);
  });

  /**
   * Given a feed that answers
   * When the screen renders
   * Then no notice appears.
   */
  it("shows no notice when the feed answers", async () => {
    vi.mocked(invoke).mockResolvedValue({ articles: [article], team_names: {}, league_name: null });

    render(<NewsTab gameState={gameWithNews()} onSelectTeam={vi.fn()} />);

    await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalled());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
