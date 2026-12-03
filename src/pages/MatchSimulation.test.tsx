import type { ReactNode } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import { resetMatchCommands } from "../components/match/matchCommands";
import MatchSimulation from "./MatchSimulation";

const navigateMock = vi.fn();
const setGameStateMock = vi.fn();
const showErrorMock = vi.fn();
let locationState: unknown = null;
let gameStoreState: {
  gameState: Record<string, unknown> | null;
  setGameState: typeof setGameStateMock;
};

vi.mock("../components/match/matchCommands", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../components/match/matchCommands")>();
  return { ...actual, resetMatchCommands: vi.fn(actual.resetMatchCommands) };
});

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("../lib/errorDialog", () => ({
  showError: (title: string, detail: string) => showErrorMock(title, detail),
}));

// The real resolver needs the full i18n instance; its own behaviour is tested in backendI18n.test.ts.
vi.mock("../utils/backendI18n", () => ({
  resolveBackendKeyError: (error: unknown, fallback: string) => {
    const message = typeof error === "string" ? error : error instanceof Error ? error.message : "";
    return message.startsWith("be.error.") ? `resolved:${message}` : fallback;
  },
}));

vi.mock("react-router-dom", () => ({
  useNavigate: () => navigateMock,
  useLocation: () => ({ state: locationState }),
}));

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, fallback?: string) => fallback ?? key,
    i18n: { language: "en" },
  }),
}));

vi.mock("../store/gameStore", () => ({
  useGameStore: () => gameStoreState,
}));

vi.mock("../store/settingsStore", () => ({
  useSettingsStore: () => ({
    settings: { match_speed: "normal" },
  }),
}));

vi.mock("../components/match/PreMatchSetup", () => ({
  default: ({
    snapshot,
    onStart,
    viewModeSlot,
  }: {
    snapshot: { home_team: { name: string } };
    onStart?: () => void;
    viewModeSlot?: ReactNode;
  }) => (
    <div data-testid="prematch">
      {snapshot.home_team.name}
      <button type="button" data-testid="prematch-start" onClick={onStart}>
        Start
      </button>
      {viewModeSlot}
    </div>
  ),
}));

vi.mock("../components/match/MatchLive", () => ({
  default: ({
    snapshot,
    preferredSpeed,
    onPreferredSpeedChange,
    onHalfTime,
    onFullTime,
  }: {
    snapshot: { home_team: { name: string } };
    preferredSpeed?: string;
    onPreferredSpeedChange?: (speed: string) => void;
    onHalfTime?: () => void;
    onFullTime?: () => void;
  }) => (
    <div data-testid="match-live-container" data-preferred-speed={preferredSpeed ?? "normal"}>
      {snapshot.home_team.name}
      <button type="button" data-testid="match-live" onClick={onFullTime}>
        Full Time
      </button>
      <button type="button" data-testid="match-trigger-halftime" onClick={onHalfTime}>
        Half Time
      </button>
      <button
        type="button"
        data-testid="match-trigger-speed-fast"
        onClick={() => onPreferredSpeedChange?.("fast")}
      >
        Fast
      </button>
    </div>
  ),
}));

vi.mock("../components/match/HalfTimeBreak", () => ({
  default: ({ onResume }: { onResume?: () => void }) => (
    <div data-testid="halftime">
      <button type="button" data-testid="halftime-resume" onClick={onResume}>
        Resume
      </button>
    </div>
  ),
}));

vi.mock("../components/match/PostMatchScreen", () => ({
  default: ({
    onContinue,
    onFinish,
    spatialResult,
    snapshot,
    onWatchReplay,
  }: {
    onContinue?: () => void;
    onFinish?: () => void;
    snapshot?: { home_possession_pct?: number; away_possession_pct?: number };
    spatialResult?: { homeGoals: number; awayGoals: number; events: unknown[] } | null;
    onWatchReplay?: () => void;
  }) => (
    <div>
      {onWatchReplay && (
        <button type="button" data-testid="postmatch-watch-replay" onClick={onWatchReplay}>
          Watch replay
        </button>
      )}
      <div data-testid="postmatch-possession">
        {snapshot?.home_possession_pct}/{snapshot?.away_possession_pct}
      </div>
      {spatialResult && (
        <div data-testid="spatial-postmatch-result">
          {spatialResult.homeGoals}-{spatialResult.awayGoals}:{spatialResult.events.length}
        </div>
      )}
      <button type="button" data-testid="postmatch-continue" onClick={onContinue}>
        Continue
      </button>
      <button type="button" data-testid="postmatch-finish" onClick={onFinish}>
        Finish Match
      </button>
    </div>
  ),
}));

vi.mock("../components/match/M12ReplayViewer", () => ({
  default: ({
    onFinish,
    onBack,
    readOnly,
  }: {
    onFinish: () => void | Promise<void>;
    onBack?: () => void;
    readOnly?: boolean;
  }) => (
    <div data-testid="m12-viewer" data-read-only={String(Boolean(readOnly))}>
      <button type="button" data-testid="m12-go-result" onClick={() => void onFinish()}>
        Go to result
      </button>
      <button type="button" data-testid="m12-back" onClick={onBack}>
        Back
      </button>
    </div>
  ),
}));

vi.mock("../components/match/RoundDigestScreen", () => ({
  default: ({
    roundSummary,
    currentFixture,
    onPressConference,
    onFinish,
  }: {
    roundSummary?: unknown;
    currentFixture?: { id: string } | null;
    onPressConference?: () => void;
    onFinish?: () => void;
  }) => (
    <div>
      <div data-testid="digest-round-summary">
        {roundSummary ? JSON.stringify(roundSummary) : "null"}
      </div>
      <div data-testid="digest-fixture">{currentFixture?.id ?? "none"}</div>
      <button type="button" data-testid="digest-press" onClick={onPressConference}>
        Press Conference
      </button>
      <button type="button" data-testid="digest-finish" onClick={onFinish}>
        Skip
      </button>
    </div>
  ),
}));

vi.mock("../components/match/PressConference", () => ({
  default: () => <div data-testid="press" />,
}));

const mockedInvoke = vi.mocked(invoke);

function makeEnginePlayer(
  overrides: Partial<Record<string, unknown>> = {},
): Record<string, unknown> {
  return {
    id: "p1",
    name: "Player One",
    position: "Goalkeeper",
    condition: 100,
    pace: 50,
    stamina: 50,
    strength: 50,
    agility: 50,
    passing: 50,
    shooting: 50,
    tackling: 50,
    dribbling: 50,
    defending: 50,
    positioning: 50,
    vision: 50,
    decisions: 50,
    composure: 50,
    aggression: 50,
    teamwork: 50,
    leadership: 50,
    handling: 50,
    reflexes: 50,
    aerial: 50,
    traits: [],
    ...overrides,
  };
}

function makeSnapshot(overrides: Partial<Record<string, unknown>> = {}): Record<string, unknown> {
  return {
    phase: "PreKickOff",
    current_minute: 0,
    home_score: 0,
    away_score: 0,
    possession: "Home",
    ball_zone: "Midfield",
    home_team: {
      id: "home1",
      name: "Home FC",
      formation: "4-4-2",
      play_style: "Balanced",
      players: [makeEnginePlayer({ id: "home-p1", name: "Home Keeper" })],
    },
    away_team: {
      id: "away1",
      name: "Away FC",
      formation: "4-4-2",
      play_style: "Balanced",
      players: [makeEnginePlayer({ id: "away-p1", name: "Away Keeper" })],
    },
    home_bench: [],
    away_bench: [],
    home_possession_pct: 50,
    away_possession_pct: 50,
    events: [],
    home_subs_made: 0,
    away_subs_made: 0,
    max_subs: 5,
    home_set_pieces: {
      free_kick_taker: null,
      corner_taker: null,
      penalty_taker: null,
      captain: null,
    },
    away_set_pieces: {
      free_kick_taker: null,
      corner_taker: null,
      penalty_taker: null,
      captain: null,
    },
    substitutions: [],
    allows_extra_time: false,
    home_yellows: {},
    away_yellows: {},
    sent_off: [],
    ...overrides,
  };
}

function makeGameState(): Record<string, unknown> {
  return {
    clock: {
      current_date: "2026-08-01",
      start_date: "2026-08-01",
    },
    manager: {
      id: "mgr1",
      first_name: "Test",
      last_name: "Manager",
      date_of_birth: "1980-01-01",
      nationality: "GB",
      reputation: 50,
      satisfaction: 50,
      fan_approval: 50,
      team_id: "home1",
      career_stats: {
        matches_managed: 0,
        wins: 0,
        draws: 0,
        losses: 0,
        trophies: 0,
        best_finish: null,
      },
      career_history: [],
    },
    teams: [
      {
        id: "home1",
        name: "Home FC",
        short_name: "HOM",
        country: "England",
        city: "Home City",
        stadium_name: "Home Ground",
        stadium_capacity: 20000,
        finance: 1000000,
        manager_id: "mgr1",
        reputation: 50,
        wage_budget: 100000,
        transfer_budget: 500000,
        season_income: 0,
        season_expenses: 0,
        formation: "4-4-2",
        play_style: "Balanced",
        training_focus: "General",
        training_intensity: "Balanced",
        training_schedule: "Balanced",
        founded_year: 1900,
        colors: { primary: "#00ff00", secondary: "#ffffff" },
        starting_xi_ids: [],
        form: [],
        history: [],
      },
      {
        id: "away1",
        name: "Away FC",
        short_name: "AWY",
        country: "England",
        city: "Away City",
        stadium_name: "Away Ground",
        stadium_capacity: 20000,
        finance: 1000000,
        manager_id: null,
        reputation: 50,
        wage_budget: 100000,
        transfer_budget: 500000,
        season_income: 0,
        season_expenses: 0,
        formation: "4-4-2",
        play_style: "Balanced",
        training_focus: "General",
        training_intensity: "Balanced",
        training_schedule: "Balanced",
        founded_year: 1900,
        colors: { primary: "#0000ff", secondary: "#ffffff" },
        starting_xi_ids: [],
        form: [],
        history: [],
      },
    ],
    players: [],
    staff: [],
    messages: [],
    news: [],
    league: null,
    scouting_assignments: [],
    board_objectives: [],
  };
}

function makeGameStateWithFriendly(competition = "Friendly") {
  const base = makeGameState();
  return {
    ...base,
    league: {
      id: "league1",
      name: "Test League",
      fixtures: [
        {
          id: "fix1",
          competition,
          home_team_id: "home1",
          away_team_id: "away1",
          date: "2026-08-01",
          status: "Scheduled",
          result: null,
          round: 1,
          matchday: null,
        },
      ],
      standings: [],
      top_scorers: [],
    },
  };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((resolvePromise, rejectPromise) => {
    resolve = resolvePromise;
    reject = rejectPromise;
  });
  return { promise, resolve, reject };
}

describe("MatchSimulation", (): void => {
  beforeEach(function resetState(): void {
    mockedInvoke.mockReset();
    navigateMock.mockReset();
    setGameStateMock.mockReset();
    showErrorMock.mockReset();
    locationState = null;
    gameStoreState = {
      gameState: makeGameState(),
      setGameState: setGameStateMock,
    };
  });

  /**
   * Given a match screen opens
   * When it mounts
   * Then the in-play command chain is started afresh, so a hung command from an earlier match
   *      cannot hold up this one.
   */
  it("starts a fresh command chain for each match screen", async (): Promise<void> => {
    mockedInvoke.mockResolvedValueOnce(makeSnapshot());

    render(<MatchSimulation />);

    await waitFor((): void => {
      expect(resetMatchCommands).toHaveBeenCalledTimes(1);
    });
  });

  it("renders the current live snapshot when get_match_snapshot succeeds", async (): Promise<void> => {
    mockedInvoke.mockResolvedValueOnce(makeSnapshot());

    render(<MatchSimulation />);

    await waitFor((): void => {
      expect(mockedInvoke).toHaveBeenCalledWith("get_match_snapshot");
    });

    await waitFor((): void => {
      expect(screen.getByTestId("prematch")).toHaveTextContent("Home FC");
    });
  });

  /**
   * Given a prepared live fixture
   * When the manager chooses the M12 quick simulation
   * Then the spatial result returned by Tauri replaces the career state and
   *      opens the post-match flow without calling the OFM live finaliser.
   */
  it("finalizes a prepared fixture through the M12 command", async (): Promise<void> => {
    const finishedGame = makeGameState();
    mockedInvoke.mockResolvedValueOnce(makeSnapshot()).mockResolvedValueOnce({
      game: finishedGame,
      home_goals: 2,
      away_goals: 1,
      events: [],
    });

    render(<MatchSimulation />);

    await waitFor((): void => {
      expect(screen.getByRole("button", { name: "match.simulateWithM12" })).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "match.simulateWithM12" }));

    await waitFor((): void => {
      expect(mockedInvoke).toHaveBeenLastCalledWith("simulate_spatial_match");
      expect(screen.getByTestId("postmatch-finish")).toBeInTheDocument();
    });
    expect(setGameStateMock).toHaveBeenCalledWith(finishedGame);
    expect(screen.getByTestId("spatial-postmatch-result")).toHaveTextContent("2-1:0");
  });

  /**
   * Given a prepared fixture whose engine report says the home side held 62 % of the ball, while
   *       the pre-match snapshot still holds the 50/50 placeholder
   * When the manager chooses the M12 quick simulation
   * Then the post-match screen is handed the engine's possession, not the placeholder.
   */
  it("hands the post-match screen the possession the engine measured", async (): Promise<void> => {
    mockedInvoke
      .mockResolvedValueOnce(makeSnapshot({ home_possession_pct: 50, away_possession_pct: 50 }))
      .mockResolvedValueOnce({
        game: makeGameState(),
        home_goals: 0,
        away_goals: 1,
        events: [],
        home_possession: 62,
      });

    render(<MatchSimulation />);

    await waitFor((): void => {
      expect(screen.getByRole("button", { name: "match.simulateWithM12" })).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole("button", { name: "match.simulateWithM12" }));

    await waitFor((): void => {
      expect(screen.getByTestId("postmatch-possession")).toHaveTextContent("62/38");
    });
  });

  /**
   * Given a prepared fixture and a slow M12 request
   * When the manager clicks simulation twice
   * Then only one production command is sent and the loading affordance blocks both buttons.
   */
  it("prevents duplicate M12 quick simulations while the result is loading", async (): Promise<void> => {
    const response = deferred<{
      game: Record<string, unknown>;
      home_goals: number;
      away_goals: number;
      events: [];
    }>();
    mockedInvoke
      .mockResolvedValueOnce(makeSnapshot())
      .mockImplementationOnce(() => response.promise);

    render(<MatchSimulation />);

    const quickSimulation = await screen.findByRole("button", {
      name: "match.simulateWithM12",
    });
    fireEvent.click(quickSimulation);
    fireEvent.click(quickSimulation);

    expect(mockedInvoke).toHaveBeenCalledTimes(2);
    expect(quickSimulation).toBeDisabled();
    expect(screen.getByRole("status")).toHaveTextContent("dashboard.loading");

    response.resolve({ game: makeGameState(), home_goals: 3, away_goals: 2, events: [] });
    await waitFor(() => {
      expect(screen.getByTestId("spatial-postmatch-result")).toHaveTextContent("3-2:0");
    });
  });

  /**
   * Given M12 rejects before any finalisation
   * When the quick simulation is requested
   * Then the pre-match screen remains usable and exposes the translated failure.
   */
  it("keeps the fixture playable when M12 quick simulation fails", async (): Promise<void> => {
    const errorSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    try {
      mockedInvoke
        .mockResolvedValueOnce(makeSnapshot())
        .mockRejectedValueOnce(new Error("engine failed"));
      render(<MatchSimulation />);

      const quickSimulation = await screen.findByRole("button", {
        name: "match.simulateWithM12",
      });
      fireEvent.click(quickSimulation);

      await waitFor(() => {
        expect(screen.getByRole("alert")).toHaveTextContent("match.m12SimulationFailed");
      });
      expect(quickSimulation).toBeEnabled();
      expect(screen.getByTestId("prematch")).toBeInTheDocument();
    } finally {
      errorSpy.mockRestore();
    }
  });

  /**
   * Given the backend refuses to prepare the 2D match for a stated reason
   * When the manager asks to watch it in 2D
   * Then the reason is shown, not "unavailable or corrupted", and the pre-match screen stays usable.
   */
  it("says why the 2D match could not be prepared instead of calling the replay corrupted", async (): Promise<void> => {
    const errorSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    try {
      mockedInvoke
        .mockResolvedValueOnce(makeSnapshot())
        .mockRejectedValueOnce("be.error.spatialReplay.inputRejected?code=WrongStarterCount");
      render(<MatchSimulation />);

      fireEvent.click(await screen.findByRole("button", { name: "match.watchWithM12" }));

      await waitFor(() => {
        expect(screen.getByRole("alert")).toHaveTextContent(
          "resolved:be.error.spatialReplay.inputRejected?code=WrongStarterCount",
        );
      });
      expect(screen.getByRole("alert")).not.toHaveTextContent("match.replayUnavailable");
      expect(screen.getByTestId("prematch")).toBeInTheDocument();
    } finally {
      errorSpy.mockRestore();
    }
  });

  /**
   * Given an unexpected preparation failure with no translation key
   * When the manager asks to watch in 2D
   * Then the generic preparation failure is shown, not the corrupted-replay message.
   */
  it("uses the preparation wording, not the corrupted-replay one, for an unknown failure", async (): Promise<void> => {
    const errorSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    try {
      mockedInvoke
        .mockResolvedValueOnce(makeSnapshot())
        .mockRejectedValueOnce(new Error("engine exploded"));
      render(<MatchSimulation />);

      fireEvent.click(await screen.findByRole("button", { name: "match.watchWithM12" }));

      await waitFor(() => {
        expect(screen.getByRole("alert")).toHaveTextContent("match.replayPreparationFailed");
      });
    } finally {
      errorSpy.mockRestore();
    }
  });

  /**
   * Given a prepared M12 replay
   * When the manager opens 2D then goes to the result twice
   * Then the exact prepared replay is finalised once and the M12 result reaches post-match.
   */
  it("opens M12 2D then finalizes the prepared replay exactly once", async (): Promise<void> => {
    const finalize = deferred<{
      game: Record<string, unknown>;
      home_goals: number;
      away_goals: number;
      events: [{ event_type: string }];
    }>();
    mockedInvoke
      .mockResolvedValueOnce(makeSnapshot())
      .mockResolvedValueOnce({ replay_json: '{"schema_version":1}' })
      .mockImplementationOnce(() => finalize.promise);
    render(<MatchSimulation />);

    fireEvent.click(await screen.findByRole("button", { name: "match.watchWithM12" }));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenLastCalledWith("prepare_spatial_replay");
      expect(screen.getByTestId("m12-viewer")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId("m12-go-result"));
    fireEvent.click(screen.getByTestId("m12-go-result"));
    expect(mockedInvoke).toHaveBeenCalledTimes(3);

    finalize.resolve({
      game: makeGameState(),
      home_goals: 1,
      away_goals: 0,
      events: [{ event_type: "Goal" }],
    });
    await waitFor(() => {
      expect(screen.getByTestId("spatial-postmatch-result")).toHaveTextContent("1-0:1");
    });
  });

  it("restores the live match session when no snapshot exists but fixture index is provided", async (): Promise<void> => {
    const consoleWarnSpy = vi.spyOn(console, "warn").mockImplementation(() => {});
    try {
      locationState = {
        fixtureIndex: 4,
        competitionId: "cup1",
        fixtureId: "cup-fix4",
        mode: "live",
        snapshot: makeSnapshot({
          allows_extra_time: true,
          home_team: {
            id: "home1",
            name: "Boot Snapshot FC",
            formation: "4-4-2",
            play_style: "Balanced",
            players: [makeEnginePlayer({ id: "boot-p1", name: "Boot Keeper" })],
          },
        }),
      };

      mockedInvoke.mockRejectedValueOnce(new Error("No active live match"));
      mockedInvoke.mockResolvedValueOnce(
        makeSnapshot({
          home_team: {
            id: "home1",
            name: "Restored FC",
            formation: "4-4-2",
            play_style: "Balanced",
            players: [makeEnginePlayer({ id: "restore-p1", name: "Restore Keeper" })],
          },
        }),
      );

      render(<MatchSimulation />);

      await waitFor((): void => {
        expect(mockedInvoke).toHaveBeenCalledWith("start_live_match", {
          allowsExtraTime: false,
          fixtureIndex: 4,
          competitionId: "cup1",
          fixtureId: "cup-fix4",
          mode: "live",
        });
      });

      expect(screen.getByTestId("prematch")).toHaveTextContent("Restored FC");
    } finally {
      consoleWarnSpy.mockRestore();
    }
  });

  /**
   * Given a live match that cannot be restored (the backend has no such session),
   * When the match screen opens,
   * Then the manager is told why before being sent back to the dashboard, not dropped silently.
   */
  it("says why a live match could not be restored before leaving for the dashboard", async (): Promise<void> => {
    const consoleSpies = [
      vi.spyOn(console, "warn").mockImplementation(() => {}),
      vi.spyOn(console, "error").mockImplementation(() => {}),
    ];
    try {
      locationState = {
        fixtureIndex: 4,
        competitionId: "cup1",
        fixtureId: "cup-fix4",
        mode: "live",
      };
      mockedInvoke.mockRejectedValueOnce(new Error("No active live match"));
      mockedInvoke.mockRejectedValueOnce("be.error.liveMatch.notFound");

      render(<MatchSimulation />);

      await waitFor((): void => {
        expect(navigateMock).toHaveBeenCalledWith("/dashboard");
      });
      expect(showErrorMock).toHaveBeenCalledTimes(1);
      expect(showErrorMock).toHaveBeenCalledWith(
        "errors.title",
        "resolved:be.error.liveMatch.notFound",
      );
    } finally {
      for (const spy of consoleSpies) spy.mockRestore();
    }
  });

  /**
   * Given a finished match whose result cannot be stored (finish_live_match fails),
   * When full time is reached,
   * Then the manager is told, stays on the match screen and nothing is reported as finished.
   */
  it("tells the manager when the finished match could not be stored", async (): Promise<void> => {
    const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    try {
      locationState = { mode: "spectator", snapshot: makeSnapshot() };
      mockedInvoke
        .mockResolvedValueOnce(makeSnapshot())
        .mockRejectedValueOnce(new Error("disk full"));

      render(<MatchSimulation />);
      fireEvent.click(await screen.findByRole("button", { name: "match.startMatch" }));
      await waitFor((): void => {
        expect(screen.getByTestId("match-live-container")).toHaveTextContent("Home FC");
      });
      fireEvent.click(screen.getByTestId("match-live"));

      await waitFor((): void => {
        expect(showErrorMock).toHaveBeenCalledWith("errors.title", "match.finishFailed");
      });
      expect(screen.queryByTestId("postmatch-finish")).not.toBeInTheDocument();
      expect(setGameStateMock).not.toHaveBeenCalled();
      expect(navigateMock).not.toHaveBeenCalledWith("/dashboard");
    } finally {
      consoleErrorSpy.mockRestore();
    }
  });

  /**
   * Given a spectator (no line-up to set)
   * When the match screen opens
   * Then the three ways to play are offered, and only "Start Match" enters the classic live stage.
   */
  it("offers a spectator the three viewing modes before the live stage", async (): Promise<void> => {
    locationState = {
      mode: "spectator",
      snapshot: makeSnapshot(),
    };

    mockedInvoke.mockResolvedValueOnce(makeSnapshot());

    render(<MatchSimulation />);

    expect(await screen.findByRole("button", { name: "match.watchWithM12" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "match.simulateWithM12" })).toBeInTheDocument();
    expect(screen.queryByTestId("match-live-container")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "match.startMatch" }));

    expect(await screen.findByTestId("match-live-container")).toHaveTextContent("Home FC");
  });

  /**
   * Given a spectator on the choice screen
   * When they pick Watch in 2D and leave the viewer without confirming
   * Then only the preparation command ran: nothing was finalised, and the choice is still there.
   */
  it("lets a spectator watch in 2D and leave without finalising the match", async (): Promise<void> => {
    locationState = { mode: "spectator", snapshot: makeSnapshot() };
    mockedInvoke
      .mockResolvedValueOnce(makeSnapshot())
      .mockResolvedValueOnce({ replay_json: '{"schema_version":1}' });

    render(<MatchSimulation />);
    fireEvent.click(await screen.findByRole("button", { name: "match.watchWithM12" }));
    expect(await screen.findByTestId("m12-viewer")).toHaveAttribute("data-read-only", "false");

    fireEvent.click(screen.getByTestId("m12-back"));

    expect(await screen.findByRole("button", { name: "match.watchWithM12" })).toBeInTheDocument();
    const commands = mockedInvoke.mock.calls.map(([command]) => command);
    expect(commands).toEqual(["get_match_snapshot", "prepare_spatial_replay"]);
    expect(setGameStateMock).not.toHaveBeenCalled();
  });

  it("navigates away from postmatch after the finalized game has been stored", async (): Promise<void> => {
    locationState = {
      mode: "spectator",
      snapshot: makeSnapshot(),
    };

    const finishedGame = makeGameState();
    mockedInvoke.mockResolvedValueOnce(makeSnapshot()).mockResolvedValueOnce({
      game: finishedGame,
      round_summary: {
        matchday: 1,
        is_complete: true,
        pending_fixture_count: 0,
        completed_results: [],
        standings_delta: [],
        notable_upset: null,
        top_scorer_delta: [],
      },
    });

    render(<MatchSimulation />);

    fireEvent.click(await screen.findByRole("button", { name: "match.startMatch" }));
    await waitFor((): void => {
      expect(screen.getByTestId("match-live-container")).toHaveTextContent("Home FC");
    });

    fireEvent.click(screen.getByTestId("match-live"));

    await waitFor((): void => {
      expect(mockedInvoke).toHaveBeenLastCalledWith("finish_live_match");
      expect(screen.getByTestId("postmatch-finish")).toBeInTheDocument();
    });

    expect(setGameStateMock).toHaveBeenCalledWith(finishedGame);

    fireEvent.click(screen.getByTestId("postmatch-finish"));

    await waitFor((): void => {
      expect(navigateMock).toHaveBeenCalledWith("/dashboard");
    });
  });

  it("finalizes the match on full time and passes the round summary into the digest screen", async (): Promise<void> => {
    locationState = {
      mode: "live",
      snapshot: makeSnapshot(),
    };

    const finishedGame = makeGameState();
    const roundSummary = {
      matchday: 1,
      is_complete: true,
      pending_fixture_count: 0,
      completed_results: [],
      standings_delta: [],
      notable_upset: null,
      top_scorer_delta: [],
    };
    mockedInvoke.mockResolvedValueOnce(makeSnapshot()).mockResolvedValueOnce({
      game: finishedGame,
      round_summary: roundSummary,
    });

    render(<MatchSimulation />);

    // Manager sees prematch; advance to live match
    await waitFor((): void => {
      expect(screen.getByTestId("prematch-start")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId("prematch-start"));

    await waitFor((): void => {
      expect(screen.getByTestId("match-live-container")).toHaveTextContent("Home FC");
    });

    fireEvent.click(screen.getByTestId("match-live"));

    await waitFor((): void => {
      expect(mockedInvoke).toHaveBeenLastCalledWith("finish_live_match");
      expect(screen.getByTestId("postmatch-finish")).toBeInTheDocument();
    });

    expect(setGameStateMock).toHaveBeenCalledWith(finishedGame);

    // Manager clicks Continue → goes to digest
    fireEvent.click(screen.getByTestId("postmatch-continue"));

    await waitFor((): void => {
      expect(screen.getByTestId("digest-round-summary")).toBeInTheDocument();
    });

    expect(screen.getByTestId("digest-round-summary")).toHaveTextContent('"matchday":1');

    fireEvent.click(screen.getByTestId("digest-finish"));

    await waitFor((): void => {
      expect(navigateMock).toHaveBeenCalledWith("/dashboard");
    });
  });

  /**
   * Given a cup tie, which lives in the cup's competition and never in the league mirror, whose
   *       route carries its competition and fixture ids, while the league mirror holds a league
   *       match between other clubs at the route's index and the backend answers with a league
   *       round summary
   * When the match reaches the digest
   * Then the digest is given the cup tie as the match the user played, not that league match.
   */
  it("hands the digest the cup tie the route names, not the league match at its index", async (): Promise<void> => {
    const base = makeGameStateWithFriendly("League");
    const league = base.league;
    const otherLeagueMatch = {
      ...league.fixtures[0],
      id: "other-league-match",
      home_team_id: "x1",
      away_team_id: "y1",
    };
    const cupTie = { ...league.fixtures[0], id: "cup-tie", competition: "Cup" };
    locationState = {
      mode: "live",
      fixtureIndex: 0,
      competitionId: "cup1",
      fixtureId: "cup-tie",
      snapshot: makeSnapshot(),
    };
    gameStoreState = {
      gameState: {
        ...base,
        league: { ...league, fixtures: [otherLeagueMatch] },
        competitions: [
          { ...league, fixtures: [otherLeagueMatch] },
          { ...league, id: "cup1", name: "Cup", fixtures: [cupTie] },
        ],
      },
      setGameState: setGameStateMock,
    };
    mockedInvoke.mockResolvedValueOnce(makeSnapshot()).mockResolvedValueOnce({
      game: makeGameState(),
      round_summary: { matchday: 3, completed_results: [] },
    });

    render(<MatchSimulation />);

    await waitFor((): void => {
      expect(screen.getByTestId("prematch-start")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId("prematch-start"));
    await waitFor((): void => {
      expect(screen.getByTestId("match-live")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId("match-live"));
    await waitFor((): void => {
      expect(screen.getByTestId("postmatch-continue")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId("postmatch-continue"));

    await waitFor((): void => {
      expect(screen.getByTestId("digest-fixture")).toHaveTextContent("cup-tie");
    });
  });

  it("preserves user-selected match speed from first half into second half", async (): Promise<void> => {
    const mockedInvoke = vi.mocked(invoke);
    mockedInvoke.mockResolvedValueOnce(makeSnapshot());

    render(<MatchSimulation />);

    // Advance to the first-half live match view.
    await waitFor((): void => {
      expect(screen.getByTestId("prematch-start")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId("prematch-start"));

    await waitFor((): void => {
      expect(screen.getByTestId("match-live-container")).toBeInTheDocument();
    });

    // Initial preferred speed comes from settings ("normal").
    expect(screen.getByTestId("match-live-container")).toHaveAttribute(
      "data-preferred-speed",
      "normal",
    );

    // User selects fast speed during first half.
    fireEvent.click(screen.getByTestId("match-trigger-speed-fast"));

    // Trigger half-time transition.
    fireEvent.click(screen.getByTestId("match-trigger-halftime"));

    await waitFor((): void => {
      expect(screen.getByTestId("halftime")).toBeInTheDocument();
    });

    // Resume from half-time — advances to second_half stage.
    fireEvent.click(screen.getByTestId("halftime-resume"));

    // The remounted MatchLive for second half must carry the user's preferred speed.
    await waitFor((): void => {
      expect(screen.getByTestId("match-live-container")).toHaveAttribute(
        "data-preferred-speed",
        "fast",
      );
    });
  });
  /**
   * Given the match-preparation screen of a player's own match
   * When it opens
   * Then watching in 2D and the quick simulation are listed next to Start Match, each explained,
   *      and leaving the 2D viewer before confirming never finalises the match.
   */
  it("lists the viewing modes on the preparation screen and closes 2D without finalising", async (): Promise<void> => {
    mockedInvoke
      .mockResolvedValueOnce(makeSnapshot())
      .mockResolvedValueOnce({ replay_json: '{"schema_version":1}' });

    render(<MatchSimulation />);

    expect(await screen.findByText("match.viewMode.watchDesc")).toBeInTheDocument();
    expect(screen.getByText("match.viewMode.quickDesc")).toBeInTheDocument();
    expect(screen.getByText("match.viewMode.liveDesc")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "match.watchWithM12" }));
    fireEvent.click(await screen.findByTestId("m12-back"));

    expect(await screen.findByTestId("prematch")).toBeInTheDocument();
    expect(mockedInvoke.mock.calls.map(([command]) => command)).toEqual([
      "get_match_snapshot",
      "prepare_spatial_replay",
    ]);
  });

  /**
   * Given a quick simulation that stored its replay
   * When the manager opens the replay from the post-match screen and closes it
   * Then the stored document is only read (no simulation, no second finalisation) and the
   *      post-match screen comes back.
   */
  it("replays a finished quick simulation read-only from the post-match screen", async (): Promise<void> => {
    locationState = {
      fixtureIndex: 0,
      competitionId: "league-1",
      fixtureId: "fixture-1",
      mode: "live",
      snapshot: makeSnapshot(),
    };
    mockedInvoke
      .mockResolvedValueOnce(makeSnapshot())
      .mockResolvedValueOnce({ game: makeGameState(), home_goals: 2, away_goals: 1, events: [] })
      .mockResolvedValueOnce({ replay_json: '{"schema_version":1}' });

    render(<MatchSimulation />);
    fireEvent.click(await screen.findByRole("button", { name: "match.simulateWithM12" }));
    fireEvent.click(await screen.findByTestId("postmatch-watch-replay"));

    expect(await screen.findByTestId("m12-viewer")).toHaveAttribute("data-read-only", "true");
    expect(mockedInvoke).toHaveBeenLastCalledWith("load_spatial_replay", {
      competitionId: "league-1",
      fixtureId: "fixture-1",
    });

    fireEvent.click(screen.getByTestId("m12-go-result"));

    expect(await screen.findByTestId("postmatch-finish")).toBeInTheDocument();
    const commands = mockedInvoke.mock.calls.map(([command]) => command);
    expect(commands.filter((command) => command === "simulate_spatial_match")).toHaveLength(1);
    expect(commands).not.toContain("finish_spatial_replay");
    expect(commands).not.toContain("finish_live_match");
  });

  /**
   * Given a finished match whose stored replay cannot be found
   * When the manager asks to watch it
   * Then an explicit "no replay was recorded" explanation is shown instead of an empty viewer.
   */
  it("explains that no replay was recorded when the store has none", async (): Promise<void> => {
    locationState = {
      fixtureIndex: 0,
      competitionId: "league-1",
      fixtureId: "fixture-1",
      mode: "live",
      snapshot: makeSnapshot(),
    };
    mockedInvoke
      .mockResolvedValueOnce(makeSnapshot())
      .mockResolvedValueOnce({ game: makeGameState(), home_goals: 0, away_goals: 0, events: [] })
      .mockResolvedValueOnce(null);

    render(<MatchSimulation />);
    fireEvent.click(await screen.findByRole("button", { name: "match.simulateWithM12" }));
    fireEvent.click(await screen.findByTestId("postmatch-watch-replay"));

    expect(await screen.findByRole("alert")).toHaveTextContent("match.replayNotRecorded");
    expect(screen.queryByTestId("m12-viewer")).not.toBeInTheDocument();
  });
});
