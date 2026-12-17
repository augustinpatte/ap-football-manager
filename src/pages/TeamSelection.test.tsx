import { fireEvent, waitFor, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameStateData, LeagueData } from "../store/gameStore";
import { useGameStore } from "../store/gameStore";
import { createPlayer, createTeam } from "../test-utils/factories";
import { ThemeProvider } from "../context/ThemeContext";
import TeamSelection from "./TeamSelection";
import { hasLeftCareerOnPurpose, resetCareerSessionForTests } from "../services/careerSession";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const navigateMock = vi.hoisted(() => vi.fn());
vi.mock("react-router-dom", () => ({
  useNavigate: () => navigateMock,
}));

vi.mock("../services/portraitService", () => ({
  prewarmManagerSquadPortraits: vi.fn(),
}));

vi.mock("../store/gameStore", () => ({ useGameStore: vi.fn() }));

// One `t` for every render, as react-i18next gives: a fresh function each time would make anything
// memoised on it (the derived regions) a new value on every render.
const translate = vi.hoisted(
  () => (key: string, params?: Record<string, string | number>) =>
    params?.defaultValue !== undefined ? String(params.defaultValue) : key,
);
const i18nState = vi.hoisted(() => ({ language: "en" }));

vi.mock("react-i18next", () => ({
  initReactI18next: { type: "3rdParty", init: () => {} },
  useTranslation: () => ({ t: translate, i18n: i18nState }),
}));

// jsdom doesn't implement matchMedia, which ThemeProvider reads on mount.
Object.defineProperty(window, "matchMedia", {
  writable: true,
  value: vi.fn().mockImplementation((query: string) => ({
    matches: query === "(prefers-color-scheme: dark)",
    media: query,
    onchange: null,
    addListener: vi.fn(),
    removeListener: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    dispatchEvent: vi.fn(),
  })),
});

function league(overrides: Partial<LeagueData> = {}): LeagueData {
  return {
    id: "epl",
    name: "Premier League",
    season: 2025,
    scope: "Domestic",
    kind: "League",
    region_id: "europe",
    country_id: "GB",
    participant_ids: ["team-1"],
    priority: 1,
    fixtures: [],
    standings: [],
    ...overrides,
  };
}

function buildGameState(): GameStateData {
  return {
    teams: [createTeam({ id: "team-1", name: "Alpha FC", country: "GB" })],
    players: [createPlayer({ id: "p1", team_id: "team-1" })],
    competitions: [league()],
    league: null,
    manager: { first_name: "Sam", last_name: "Boss" },
  } as unknown as GameStateData;
}

describe("TeamSelection", () => {
  beforeEach(() => {
    navigateMock.mockReset();
    resetCareerSessionForTests();
    vi.mocked(useGameStore).mockReturnValue({
      gameState: buildGameState(),
      setGameState: vi.fn(),
      setGameActive: vi.fn(),
    } as unknown as ReturnType<typeof useGameStore>);
  });

  it("renders the scope panel, the club grid, and the selected-team sidebar", () => {
    render(
      <ThemeProvider>
        <TeamSelection />
      </ThemeProvider>,
    );

    // Page chrome + scope panel
    expect(screen.getByText("teamSelect.title")).toBeInTheDocument();
    expect(screen.getByText("teamSelect.simulationScope")).toBeInTheDocument();

    // Club grid renders the team; sidebar auto-selects the first team, so the
    // club name appears in both the card and the sidebar header.
    expect(screen.getAllByText("Alpha FC").length).toBeGreaterThanOrEqual(2);

    // Confirm button reflects the auto-selected club.
    expect(screen.getByText("teamSelect.manage")).toBeInTheDocument();
  });

  /**
   * Given the player is choosing a club for a career that has none yet
   * When they press the back arrow
   * Then they go to the menu and the menu is told it is their own doing, so it does not resume them
   */
  it("goes_back_to_the_menu_on_purpose_through_a_named_control", () => {
    render(
      <ThemeProvider>
        <TeamSelection />
      </ThemeProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "common.back" }));

    expect(navigateMock).toHaveBeenCalledWith("/");
    expect(hasLeftCareerOnPurpose()).toBe(true);
  });

  /**
   * Given a club is selected and the backend is still building the career
   * When the player confirms the club
   * Then the screen says what is happening in a status region while the single backend call is
   *      pending, and shows no such message before the player confirms.
   */
  it("tells the player the career is being built while the backend call is pending", async () => {
    vi.mocked(invoke).mockReturnValue(new Promise(() => {}));
    render(
      <ThemeProvider>
        <TeamSelection />
      </ThemeProvider>,
    );
    expect(screen.queryByRole("status")).not.toBeInTheDocument();

    fireEvent.click(screen.getByText("teamSelect.manage"));

    expect(await screen.findByRole("status")).toHaveTextContent("teamSelect.preparingTitle");
  });

  /**
   * Given the selected club has no domestic league the game can play
   * When the backend says so
   * Then the confirm button is disabled and the screen says why, instead of letting the player
   *      begin a career that can never finish a season.
   */
  it("blocks_a_club_without_a_playable_league_and_says_why", async () => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (command) =>
      command === "get_club_playability" ? { playable: false, league_id: null } : undefined,
    );
    render(
      <ThemeProvider>
        <TeamSelection />
      </ThemeProvider>,
    );

    expect(await screen.findByRole("status")).toHaveTextContent("teamSelect.clubNotPlayable");
    const confirm = screen.getByRole("button", { name: /teamSelect\.manage/ });
    // Still focusable, so a keyboard user reaches it and hears why it does nothing.
    expect(confirm).toHaveAttribute("aria-disabled", "true");
    expect(confirm).not.toBeDisabled();
    expect(confirm).toHaveAccessibleDescription("teamSelect.clubNotPlayable");
    fireEvent.click(confirm);
    expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("select_team", expect.anything());
    expect(invoke).toHaveBeenCalledWith("get_club_playability", { teamId: "team-1" });
  });

  it("leaves_a_playable_club_confirmable", async () => {
    vi.mocked(invoke).mockImplementation(async (command) =>
      command === "get_club_playability" ? { playable: true, league_id: "epl" } : undefined,
    );
    render(
      <ThemeProvider>
        <TeamSelection />
      </ThemeProvider>,
    );

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("get_club_playability", { teamId: "team-1" }),
    );
    // Let the answer land before looking for what it must not have caused.
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.queryByText("teamSelect.clubNotPlayable")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /teamSelect\.manage/ })).not.toHaveAttribute(
      "aria-disabled",
    );
  });
});
