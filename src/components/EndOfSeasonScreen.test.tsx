import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { describe, expect, it, vi } from "vitest";

import type { GameStateData, SeasonAwardsData } from "../store/gameStore";
import EndOfSeasonScreen from "./EndOfSeasonScreen";
import { createSeasonContext } from "../test-utils/factories";

const setShowFiredModal = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, string | number>) => {
      if (key === "endOfSeason.seasonComplete") return "Season complete";
      if (key === "endOfSeason.seasonLine") return `Season ${params?.season} ${params?.league}`;
      if (key === "endOfSeason.position") return "Position";
      if (key === "endOfSeason.points") return "Points";
      if (key === "endOfSeason.finalStandings") return "Final standings";
      if (key === "endOfSeason.processing") return "Processing";
      if (key === "endOfSeason.startNextSeason") return "Start next season";
      if (key === "endOfSeason.statsArchived") return "Stats archived";
      if (key === "endOfSeason.continueDashboard") return "Continue to dashboard";
      if (key === "awardsCeremony.title") return "Awards Ceremony";
      if (key === "awardsCeremony.subtitle") return `Season ${params?.season} in ${params?.league}`;
      if (key === "awardsCeremony.managerOfSeason") return "Manager of the Season";
      if (key === "awardsCeremony.continue") return "Continue to dashboard";
      if (key === "awardsCeremony.goals") return "Goals";
      if (key === "awardsCeremony.rating") return "Rating";
      if (key === "awardsCeremony.winRate") return "Win rate";
      if (key === "common.won") return "W";
      if (key === "common.drawn") return "D";
      if (key === "common.lost") return "L";
      if (key === "common.gf") return "GF";
      if (key === "common.ga") return "GA";
      if (key === "common.place.1") return "1st";
      if (key === "common.place.2") return "2nd";
      if (key === "common.place.3") return "3rd";
      if (key === "common.place.other") return `${params?.n}th`;
      return key;
    },
    i18n: { language: "en" },
  }),
}));

// The real resolver needs the full i18n instance; its own behaviour is tested in backendI18n.test.ts.
vi.mock("../utils/backendI18n", () => ({
  resolveBackendKeyError: (error: unknown, fallback: string) => {
    const message = typeof error === "string" ? error : error instanceof Error ? error.message : "";
    return message.startsWith("be.error.") ? `resolved:${message}` : fallback;
  },
}));

vi.mock("../store/gameStore", async () => {
  const actual = await vi.importActual<typeof import("../store/gameStore")>("../store/gameStore");
  return {
    ...actual,
    useGameStore: (selector: (state: { setShowFiredModal: typeof setShowFiredModal }) => unknown) =>
      selector({ setShowFiredModal }),
  };
});

function createAwards(): SeasonAwardsData {
  return {
    golden_boot: [
      {
        player_id: "player-1",
        player_name: "Victor Vale",
        team_id: "team-1",
        team_name: "Alpha FC",
        value: 24,
      },
    ],
    assist_king: [],
    player_of_year: [
      {
        player_id: "player-1",
        player_name: "Victor Vale",
        team_id: "team-1",
        team_name: "Alpha FC",
        value: 7.8,
      },
    ],
    clean_sheet_king: [],
    most_appearances: [],
    young_player: [],
    manager_of_season: [
      {
        manager_id: "manager-1",
        manager_name: "Jane Doe",
        team_id: "team-1",
        team_name: "Alpha FC",
        value: 79,
        win_rate: 66,
      },
    ],
  };
}

function createGameState(): GameStateData {
  return {
    season_context: createSeasonContext(),
    clock: {
      current_date: "2026-05-20T00:00:00Z",
      start_date: "2025-07-01T00:00:00Z",
    },
    manager: {
      display_name: "Jane Doe",
      id: "manager-1",
      first_name: "Jane",
      last_name: "Doe",
      date_of_birth: "1980-01-01",
      nationality: "ENG",
      football_nation: "ENG",
      reputation: 72,
      satisfaction: 63,
      fan_approval: 61,
      team_id: "team-1",
      career_stats: {
        matches_managed: 38,
        wins: 25,
        draws: 8,
        losses: 5,
        trophies: 2,
        best_finish: 1,
      },
      career_history: [],
    },
    managers: [],
    teams: [
      {
        id: "team-1",
        name: "Alpha FC",
        short_name: "ALP",
        country: "ENG",
        city: "London",
        stadium_name: "Alpha Ground",
        stadium_capacity: 30000,
        finance: 1000000,
        manager_id: "manager-1",
        reputation: 650,
        wage_budget: 500000,
        transfer_budget: 750000,
        season_income: 0,
        season_expenses: 0,
        formation: "4-3-3",
        play_style: "Balanced",
        training_focus: "General",
        training_intensity: "Balanced",
        training_schedule: "Balanced",
        founded_year: 1900,
        colors: { primary: "#000000", secondary: "#ffffff" },
        starting_xi_ids: [],
        form: [],
        history: [],
      },
      {
        id: "team-2",
        name: "Beta FC",
        short_name: "BET",
        country: "ENG",
        city: "Manchester",
        stadium_name: "Beta Ground",
        stadium_capacity: 28000,
        finance: 1000000,
        manager_id: "manager-2",
        reputation: 620,
        wage_budget: 500000,
        transfer_budget: 750000,
        season_income: 0,
        season_expenses: 0,
        formation: "4-3-3",
        play_style: "Balanced",
        training_focus: "General",
        training_intensity: "Balanced",
        training_schedule: "Balanced",
        founded_year: 1902,
        colors: { primary: "#111111", secondary: "#eeeeee" },
        starting_xi_ids: [],
        form: [],
        history: [],
      },
    ],
    players: [],
    staff: [],
    messages: [],
    news: [],
    league: {
      id: "league-1",
      name: "Premier League",
      season: 6,
      standings: [
        {
          team_id: "team-1",
          played: 38,
          won: 25,
          drawn: 8,
          lost: 5,
          goals_for: 72,
          goals_against: 30,
          points: 83,
        },
        {
          team_id: "team-2",
          played: 38,
          won: 22,
          drawn: 9,
          lost: 7,
          goals_for: 65,
          goals_against: 35,
          points: 75,
        },
      ],
      fixtures: [],
      transfer_log: [],
    },
    scouting_assignments: [],
    board_objectives: [],
  };
}

describe("EndOfSeasonScreen", () => {
  /**
   * Given a finished season whose rollover the backend refuses,
   * When the manager presses Start next season,
   * Then they are told why, nothing is applied, and the button works again for a retry.
   */
  it("says so when the next season cannot be started, and lets the manager retry", async () => {
    const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockRejectedValueOnce("be.error.seasonNotComplete");
    const onGameUpdate = vi.fn();
    render(<EndOfSeasonScreen gameState={createGameState()} onGameUpdate={onGameUpdate} />);

    fireEvent.click(screen.getByRole("button", { name: "Start next season" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "resolved:be.error.seasonNotComplete",
    );
    expect(onGameUpdate).not.toHaveBeenCalled();
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Start next season" })).toBeEnabled();
    });
    consoleErrorSpy.mockRestore();
  });

  /** Given an unexpected failure with no translation key, then a generic translated sentence is shown. */
  it("falls back to a generic sentence for an unknown failure", async () => {
    const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockRejectedValueOnce(new Error("database is locked"));
    render(<EndOfSeasonScreen gameState={createGameState()} onGameUpdate={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Start next season" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("endOfSeason.advanceFailed");
    consoleErrorSpy.mockRestore();
  });

  it("shows the awards ceremony after advancing to the next season", async () => {
    vi.mocked(invoke).mockResolvedValue({
      game: createGameState(),
      summary: {
        season: 6,
        league_name: "Premier League",
        champion_id: "team-1",
        champion_name: "Alpha FC",
        user_position: 1,
        user_points: 83,
        user_won: 25,
        user_drawn: 8,
        user_lost: 5,
        user_goals_for: 72,
        user_goals_against: 30,
        golden_boot_player: "Victor Vale",
        golden_boot_goals: 24,
        poty_player: "Victor Vale",
        poty_rating: 7.8,
        total_teams: 2,
        season_awards: createAwards(),
      },
    });

    const onGameUpdate = vi.fn();

    render(<EndOfSeasonScreen gameState={createGameState()} onGameUpdate={onGameUpdate} />);

    fireEvent.click(screen.getByRole("button", { name: "Start next season" }));

    expect(await screen.findByText("Awards Ceremony")).toBeInTheDocument();
    expect(screen.getAllByText("Manager of the Season").length).toBeGreaterThan(0);
    expect(screen.getByText("Jane Doe")).toBeInTheDocument();
    expect(onGameUpdate).toHaveBeenCalled();
  });

  // The panel is tested alone; this is the wiring: once the season has rolled over, the screen
  // asks for the review of the season that just ended, at the manager's current club (no club is
  // named), and shows the review's answer, not a stale or invented one.
  it("asks for the review of the season that just ended once the rollover is done", async () => {
    const summary = {
      season: 6,
      league_name: "Premier League",
      champion_id: "team-1",
      champion_name: "Alpha FC",
      user_position: 1,
      user_points: 83,
      user_won: 25,
      user_drawn: 8,
      user_lost: 5,
      user_goals_for: 72,
      user_goals_against: 30,
      golden_boot_player: "Victor Vale",
      golden_boot_goals: 24,
      poty_player: "Victor Vale",
      poty_rating: 7.8,
      total_teams: 2,
      season_awards: createAwards(),
    };
    vi.mocked(invoke).mockImplementation(async (command: string) =>
      command === "get_season_review" ? null : { game: createGameState(), summary },
    );

    render(<EndOfSeasonScreen gameState={createGameState()} onGameUpdate={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Start next season" }));

    expect(await screen.findByText("Awards Ceremony")).toBeInTheDocument();
    // The ceremony comes first; the review is on the screen that follows it.
    expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("get_season_review", expect.anything());
    fireEvent.click(screen.getByRole("button", { name: /continue/i }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("get_season_review", {
        season: 6,
        clubId: null,
      }),
    );
    expect(await screen.findByText("seasonReview.notRecorded")).toBeInTheDocument();
  });

  // The backend crowns the champion from the competition's own tiebreakers (head-to-head first in
  // some countries) and sends the table already in order; the screen must show that order, not
  // re-rank by goal difference and contradict the champion, promotion and relegation it decided.
  it("shows the backend's finishing order when the competition authors its tiebreakers", () => {
    const game = createGameState();
    const league = game.league;
    if (!league) throw new Error("fixture has a league");
    const [alpha, beta] = league.standings;
    game.league = {
      ...league,
      rules: {
        format: "LeagueTable",
        counts_in_season_flow: true,
        tiebreakers: ["Points", "HeadToHeadPoints"],
      },
      standings: [
        { ...beta, points: 83, goals_for: 60, goals_against: 40 },
        { ...alpha, points: 83, goals_for: 72, goals_against: 30 },
      ],
    };

    render(<EndOfSeasonScreen gameState={game} onGameUpdate={vi.fn()} />);

    expect(screen.getByText("2nd")).toBeInTheDocument();
    expect(screen.queryByText("1st")).not.toBeInTheDocument();
    expect(screen.getByText("endOfSeason.leagueChampions")).toBeInTheDocument();
  });

  // The summary is the backend's account of the rollover: whether the club went up or down and
  // what became of the cups it entered. The last step of the season must say so.
  it("tells the manager about the promotion and the cups after the season rolls over", async () => {
    vi.mocked(invoke).mockResolvedValue({
      game: createGameState(),
      summary: {
        season: 6,
        league_name: "Premier League",
        champion_id: "team-2",
        champion_name: "Beta FC",
        user_position: 2,
        user_points: 75,
        user_won: 22,
        user_drawn: 9,
        user_lost: 7,
        user_goals_for: 65,
        user_goals_against: 35,
        golden_boot_player: "",
        golden_boot_goals: 0,
        poty_player: "",
        poty_rating: 0,
        total_teams: 2,
        season_awards: createAwards(),
        user_division_move: "Promoted",
        user_next_league_id: "league-1",
        user_next_league_name: "Premier League",
        user_cup_results: [
          {
            competition_id: "cup-1",
            competition_name: "League Cup",
            champion_id: "team-1",
            champion_name: "Alpha FC",
            user_won: true,
          },
          {
            competition_id: "cup-2",
            competition_name: "Super Cup",
            champion_id: "team-2",
            champion_name: "Beta FC",
            user_won: false,
          },
        ],
      },
    });

    render(<EndOfSeasonScreen gameState={createGameState()} onGameUpdate={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Start next season" }));
    fireEvent.click(await screen.findByRole("button", { name: "Continue to dashboard" }));

    expect(await screen.findByText("endOfSeason.promoted")).toBeInTheDocument();
    expect(screen.getByText("endOfSeason.cupWon")).toBeInTheDocument();
    expect(screen.getByText("endOfSeason.cupLost")).toBeInTheDocument();
  });

  it("does not announce a division change for a club that stayed, and lists no cup it skipped", async () => {
    vi.mocked(invoke).mockResolvedValue({
      game: createGameState(),
      summary: {
        season: 6,
        league_name: "Premier League",
        champion_id: "team-1",
        champion_name: "Alpha FC",
        user_position: 1,
        user_points: 83,
        user_won: 25,
        user_drawn: 8,
        user_lost: 5,
        user_goals_for: 72,
        user_goals_against: 30,
        golden_boot_player: "",
        golden_boot_goals: 0,
        poty_player: "",
        poty_rating: 0,
        total_teams: 2,
        season_awards: createAwards(),
        user_division_move: "Stayed",
        user_next_league_id: "league-1",
        user_next_league_name: "Premier League",
        user_cup_results: [],
      },
    });

    render(<EndOfSeasonScreen gameState={createGameState()} onGameUpdate={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Start next season" }));
    fireEvent.click(await screen.findByRole("button", { name: "Continue to dashboard" }));

    expect(await screen.findByText("endOfSeason.stayedUp")).toBeInTheDocument();
    expect(screen.queryByText("endOfSeason.promoted")).not.toBeInTheDocument();
    expect(screen.queryByText("endOfSeason.cupResults")).not.toBeInTheDocument();
  });

  /**
   * Given a manager whose club is in no table of the league on screen (no domestic league),
   * When the season is up for rollover and then rolled over,
   * Then no table or position is shown as theirs, the note says why, and after the rollover there
   *      is no awards ceremony or season review for a season they did not play.
   */
  it("shows no table as the managers own when their club has no domestic league", async () => {
    const state = createGameState();
    state.manager.team_id = "team-3";
    state.teams.push({ ...state.teams[0], id: "team-3", name: "Gamma FC" });
    vi.mocked(invoke).mockResolvedValue({
      game: state,
      summary: {
        season: 6,
        league_name: "",
        champion_id: "",
        champion_name: "",
        user_position: 0,
        user_points: 0,
        user_won: 0,
        user_drawn: 0,
        user_lost: 0,
        user_goals_for: 0,
        user_goals_against: 0,
        golden_boot_player: "",
        golden_boot_goals: 0,
        poty_player: "",
        poty_rating: 0,
        total_teams: 0,
        season_awards: createAwards(),
        without_user_division: true,
      },
    });

    render(<EndOfSeasonScreen gameState={state} onGameUpdate={vi.fn()} />);

    expect(screen.getByRole("note")).toHaveTextContent("endOfSeason.noOwnTable");
    expect(screen.queryByText("Position")).not.toBeInTheDocument();
    expect(screen.queryByText("Final standings")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Start next season" }));

    expect(await screen.findByText("Continue to dashboard")).toBeInTheDocument();
    expect(screen.queryByText("Awards Ceremony")).not.toBeInTheDocument();
  });
});
