import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import MatchSimulation from "./MatchSimulation";
import { ThemeProvider } from "../context/ThemeContext";
import PostMatchScreen from "../components/match/PostMatchScreen";
import { settleSnapshot } from "../components/match/finalResult";
import managedResult from "../components/match/fixtures/managedMatchResult.json";
import type { MatchSnapshot } from "../components/match/types";
import type { GameStateData } from "../store/gameStore";

/*
 * The managed match here is a REAL one: `managedMatchResult.json` is the `MatchResult` the Rust test
 * `the_stored_report_of_a_managed_match_agrees_with_its_timeline_and_survives_a_reload` read back
 * from a fresh SQLite reload after playing an interactive M12 match (1-3, 27 shots, a caution, two
 * substitutions). Everything else — the page, the real PostMatchScreen, the store hand-off — is the
 * production code; only the Tauri bridge and the interactive screen's own UI are stand-ins.
 */

const setGameStateMock = vi.fn();
let gameStoreState: {
  gameState: Record<string, unknown> | null;
  setGameState: typeof setGameStateMock;
};

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../lib/errorDialog", () => ({ showError: vi.fn() }));
vi.mock("../utils/backendI18n", () => ({ resolveBackendKeyError: (_e: unknown, f: string) => f }));
const navigateMock = vi.fn();
vi.mock("react-router-dom", () => ({
  useNavigate: () => navigateMock,
  useLocation: () => ({ state: null }),
}));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, string | number> | string) =>
      typeof params === "object" && params !== null && "team" in params
        ? `${key}:${params.team}`
        : key,
    i18n: { language: "en" },
  }),
}));
vi.mock("../store/gameStore", () => ({ useGameStore: () => gameStoreState }));
vi.mock("../store/settingsStore", () => ({
  useSettingsStore: () => ({ settings: { match_speed: "normal" } }),
}));
vi.mock("../components/match/PreMatchSetup", () => ({
  default: ({ viewModeSlot }: { viewModeSlot?: React.ReactNode }) => (
    <div data-testid="prematch">{viewModeSlot}</div>
  ),
}));
vi.mock("../components/match/InteractiveMatchScreen", () => ({
  default: ({ onFinished }: { onFinished: (response: unknown) => void }) => (
    <button
      type="button"
      data-testid="finish-managed"
      onClick={() => onFinished({ game: finishedGame(managedResult) })}
    >
      Finish managed match
    </button>
  ),
}));
Object.defineProperty(window, "matchMedia", {
  writable: true,
  value: vi.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addListener: vi.fn(),
    removeListener: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    dispatchEvent: vi.fn(),
  })),
});

const mockedInvoke = vi.mocked(invoke);

function enginePlayer(id: string): Record<string, unknown> {
  return { id, name: `Name ${id}`, position: "Midfielder", condition: 100, ovr: 70 };
}

const HOME_IDS = Array.from({ length: 16 }, (_, i) => `home-p${i}`);
const AWAY_IDS = Array.from({ length: 16 }, (_, i) => `away-p${i}`);

function preMatchSnapshot(): Record<string, unknown> {
  return {
    phase: "PreKickOff",
    current_minute: 0,
    home_score: 0,
    away_score: 0,
    possession: "Home",
    ball_zone: "Midfield",
    events: [],
    home_possession_pct: 50,
    away_possession_pct: 50,
    home_team: {
      id: "home",
      name: "Home FC",
      formation: "4-4-2",
      play_style: "Balanced",
      players: HOME_IDS.slice(0, 11).map(enginePlayer),
    },
    away_team: {
      id: "away",
      name: "Away FC",
      formation: "4-4-2",
      play_style: "Balanced",
      players: AWAY_IDS.slice(0, 11).map(enginePlayer),
    },
    home_bench: HOME_IDS.slice(11).map(enginePlayer),
    away_bench: AWAY_IDS.slice(11).map(enginePlayer),
    substitutions: [],
    home_set_pieces: {},
    away_set_pieces: {},
  };
}

function finishedGame(result: unknown): Record<string, unknown> {
  const team = (id: string) => ({
    id,
    name: `${id} FC`,
    short_name: id.toUpperCase().slice(0, 3),
    colors: { primary: "#000000", secondary: "#ffffff" },
    history: [],
  });
  return {
    clock: { current_date: "2025-06-15", start_date: "2025-06-15" },
    manager: { id: "mgr1", team_id: "home" },
    teams: [team("home"), team("away")],
    players: [],
    staff: [],
    messages: [],
    news: [],
    competitions: [],
    league: {
      id: "competition-m12-1",
      name: "League",
      standings: [],
      top_scorers: [],
      fixtures: [
        {
          id: "fixture-m12-1",
          competition: "League",
          competition_id: "competition-m12-1",
          home_team_id: "home",
          away_team_id: "away",
          date: "2025-06-15",
          status: "Completed",
          result,
          round: 1,
          matchday: null,
        },
      ],
    },
  };
}

/** The numbers beside a statistic's label, home first, as the player reads them. */
function statRow(label: string): string[] {
  const row = screen.getByRole("group", { name: label });
  return Array.from(row.querySelectorAll("[data-stat-value]")).map((node) => {
    // The team name a screen reader is given is not part of what the player sees.
    const copy = node.cloneNode(true) as Element;
    for (const hidden of Array.from(copy.querySelectorAll(".sr-only"))) hidden.remove();
    return (copy.textContent ?? "").trim();
  });
}

describe("the post-match report of a managed match", () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
    setGameStateMock.mockReset();
    gameStoreState = { gameState: finishedGame(null), setGameState: setGameStateMock };
    setGameStateMock.mockImplementation((game: Record<string, unknown>) => {
      gameStoreState = { gameState: game, setGameState: setGameStateMock };
    });
  });

  /**
   * Given a real managed M12 match that the engine recorded as 11 v 16 shots (3 v 9 on target),
   *       3 v 3 fouls, 0 v 1 corners and one caution, finished through the interactive screen
   *       (whose finish returns no event list)
   * When the immediate post-match report opens
   * Then every statistic is the stored report's, the scorers and the substitutions are the match's,
   *      and nothing reads "no goals" or zero where the engine recorded a figure.
   */
  it("shows the stored report's statistics, scorers and substitutions right after the match", async () => {
    mockedInvoke.mockResolvedValue(preMatchSnapshot());
    render(
      <ThemeProvider>
        <MatchSimulation />
      </ThemeProvider>,
    );
    fireEvent.click(await screen.findByRole("button", { name: "match.interactive.manage" }));
    fireEvent.click(await screen.findByTestId("finish-managed"));

    fireEvent.click(await screen.findByRole("tab", { name: /match\.matchReport/ }));
    expect(statRow("match.shots")).toEqual(["11", "16"]);
    expect(statRow("match.shotsOnTarget")).toEqual(["3", "9"]);
    expect(statRow("match.fouls")).toEqual(["3", "3"]);
    expect(statRow("match.corners")).toEqual(["0", "1"]);
    expect(statRow("match.yellowCards")).toEqual(["1", "0"]);

    const scorers = screen.getByRole("region", { name: "match.scorers" });
    expect(within(scorers).queryByText("match.noGoals")).not.toBeInTheDocument();
    for (const minute of ["87'", "14'", "67'", "72'"]) {
      expect(within(scorers).getByText(minute)).toBeInTheDocument();
    }
    const subs = screen.getByRole("region", { name: "match.substitutions" });
    expect(within(subs).getAllByText(/'$/)).toHaveLength(2);
    expect(screen.queryByText("match.quietMatch")).not.toBeInTheDocument();

    // The marks are the stored report's, for the substitute who came on as well as the starters.
    fireEvent.click(screen.getByRole("tab", { name: /match\.playerRatings/ }));
    const marks = managedResult.report.player_ratings as Record<string, number>;
    for (const id of ["home-p12", "home-p5"]) {
      expect(screen.getAllByText(marks[id].toFixed(1)).length).toBeGreaterThan(0);
    }
  });

  /**
   * Given the same match as the career stored it and a fresh reader loaded it back (the fixture is
   *       that reload), with the page holding no event list of its own
   * When the report is opened again
   * Then it shows the same statistics as the immediate one, and the stored marks of the same players.
   */
  it("shows the same report when the stored match is opened again after a reload", () => {
    const game = finishedGame(managedResult) as unknown as GameStateData;
    const snapshot = settleSnapshot(preMatchSnapshot() as unknown as MatchSnapshot, {
      fixture: game.league?.fixtures[0] ?? null,
      finalized: true,
      spatialResult: null,
    });
    render(
      <ThemeProvider>
        <PostMatchScreen
          snapshot={snapshot}
          gameState={game}
          userSide="Home"
          isSpectator={false}
          importantEvents={[]}
          storedResult={game.league?.fixtures[0]?.result ?? null}
          onContinue={() => {}}
          onFinish={() => {}}
        />
      </ThemeProvider>,
    );
    fireEvent.click(screen.getByRole("tab", { name: /match\.matchReport/ }));
    expect(statRow("match.shots")).toEqual(["11", "16"]);
    expect(statRow("match.shotsOnTarget")).toEqual(["3", "9"]);
    expect(statRow("match.fouls")).toEqual(["3", "3"]);
    expect(statRow("match.corners")).toEqual(["0", "1"]);
    expect(statRow("match.yellowCards")).toEqual(["1", "0"]);
    fireEvent.click(screen.getByRole("tab", { name: /match\.playerRatings/ }));
    const marks = managedResult.report.player_ratings as Record<string, number>;
    const best = Math.max(
      ...Object.keys(marks)
        .filter((id) => id.startsWith("home-"))
        .map((id) => marks[id]),
    );
    expect(screen.getAllByText(best.toFixed(1)).length).toBeGreaterThan(0);
  });
});
