import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import type { FixtureData, GameStateData, TeamData } from "../../store/gameStore";
import type { MatchdayGroup, ScheduleSlice } from "../../services/scheduleService";
import { formatMatchDate } from "../../lib/dateFormatting";
import ScheduleTab from "./ScheduleTab";
import { createSeasonContext } from "../../test-utils/factories";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("../match/M12ReplayViewer", () => ({
  default: ({
    replayJson,
    onBack,
    teams,
    playerNames,
  }: {
    replayJson: string;
    onBack?: () => void;
    teams?: ReadonlyArray<{ id: string; name: string }>;
    playerNames?: Readonly<Record<string, string>>;
  }) => (
    <div
      data-testid="historical-m12-viewer"
      data-teams={(teams ?? []).map((team) => team.name).join("|")}
      data-players={Object.keys(playerNames ?? {}).length}
    >
      {replayJson}
      <button type="button" data-testid="historical-m12-back" onClick={onBack}>
        Back
      </button>
    </div>
  ),
}));

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, string | number> | string) => {
      if (key === "schedule.noLeague") return "No league";
      if (key === "schedule.fixtures") return "Fixtures";
      if (key === "schedule.standings") return "Standings";
      if (key === "schedule.international") return "International";
      if (key === "schedule.internationalDuty") return "On International Duty";
      if (key === "schedule.promotionZone") return "Promotion";
      if (key === "schedule.relegationZone") return "Relegation";
      if (key === "schedule.loadMore") return "Load more";
      if (key === "schedule.nextMatch") return "Next match";
      if (key === "schedule.movedFrom")
        return `Moved from ${(params as Record<string, string>)?.date}`;
      if (key === "schedule.noUpcoming") return "No upcoming fixtures.";
      if (key === "schedule.pastResults") return "Past results";
      if (key === "schedule.calendar.title") return "Calendar";
      if (key === "schedule.calendar.prevMonth") return "Previous month";
      if (key === "schedule.calendar.nextMonth") return "Next month";
      if (key === "schedule.season") return `Season ${(params as Record<string, number>)?.number}`;
      if (key === "tournaments.competitions.worldCup") return "Copa do Mundo 2026";
      if (key === "common.matchday") return `Matchday ${(params as Record<string, number>)?.n}`;
      if (key === "season.friendly") return "Friendly";
      if (key === "common.team") return "Team";
      if (key === "common.viewTeam") return "View team";
      if (key === "common.played") return "P";
      if (key === "common.won") return "W";
      if (key === "common.drawn") return "D";
      if (key === "common.lost") return "L";
      if (key === "common.gf") return "GF";
      if (key === "common.ga") return "GA";
      if (key === "common.gd") return "GD";
      if (key === "common.pts") return "Pts";
      if (typeof params === "string") return params;
      if (params && typeof params === "object" && "defaultValue" in params)
        return params.defaultValue as string;
      return key;
    },
    i18n: { language: "en" },
  }),
}));

const mockedInvoke = vi.mocked(invoke);

/** The career's recordings in the replay tests: one dropped, the others kept. */
const REPLAYS = {
  limit: 5,
  replays: [
    ...["replay-1", "missing-replay", "slow-replay", "broken-replay"].map((fixture_id) => ({
      competition_id: "league-1",
      fixture_id,
      kept: true,
    })),
    { competition_id: "league-1", fixture_id: "old-replay", kept: false },
    { competition_id: "cup-1", fixture_id: "cup-replay", kept: true },
  ],
};

/** The Schedule tab opens on "My matches"; the older tests exercise the single-competition views. */
function openCalendar(): void {
  const calendar = screen.queryByRole("button", { name: "Calendar" });
  if (calendar) fireEvent.click(calendar);
}

// ─── Helpers ────────────────────────────────────────────────────────────────

function makeTeam(overrides: Partial<TeamData> = {}): TeamData {
  return {
    id: "team-1",
    name: "Alpha FC",
    short_name: "ALP",
    country: "GB",
    city: "London",
    stadium_name: "Alpha Ground",
    stadium_capacity: 30000,
    finance: 500000,
    manager_id: "manager-1",
    reputation: 50,
    wage_budget: 50000,
    transfer_budget: 250000,
    season_income: 0,
    season_expenses: 0,
    formation: "4-4-2",
    play_style: "Balanced",
    training_focus: "General",
    training_intensity: "Balanced",
    training_schedule: "Balanced",
    founded_year: 1900,
    colors: { primary: "#000000", secondary: "#ffffff" },
    starting_xi_ids: [],
    form: [],
    history: [],
    ...overrides,
  };
}

function makeFixture(overrides: Partial<FixtureData> = {}): FixtureData {
  return {
    competitive: true,
    advancing_team_id: null,
    id: "fixture-1",
    matchday: 1,
    date: "2026-08-01",
    home_team_id: "team-1",
    away_team_id: "team-2",
    competition: "League",
    status: "Completed",
    result: { home_goals: 2, away_goals: 1, home_scorers: [], away_scorers: [] },
    ...overrides,
  };
}

function makeGroup(overrides: Partial<MatchdayGroup> = {}): MatchdayGroup {
  return {
    key: "league-1-league-1",
    date: "2026-09-05",
    matchday: 1,
    competition: "League",
    is_next_user_match: false,
    fixtures: [
      {
        id: "fix-1",
        matchday: 1,
        date: "2026-09-05",
        home_team_id: "team-1",
        home_team_name: "Alpha FC",
        away_team_id: "team-2",
        away_team_name: "Beta FC",
        competition: "League",
        competition_id: "league-1",
        status: "Scheduled",
        result: null,
      },
    ],
    ...overrides,
  };
}

function makeSlice(overrides: Partial<ScheduleSlice> = {}): ScheduleSlice {
  return {
    competition_id: "league-1",
    competition_name: "Premier League",
    today: "2026-08-15",
    past_groups: [],
    upcoming_groups: [makeGroup({ is_next_user_match: true })],
    next_user_match_date: "2026-09-05",
    ...overrides,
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

function makeGameState(withCompetition: boolean): GameStateData {
  const competition: GameStateData["competitions"] = withCompetition
    ? [
        {
          id: "league-1",
          name: "Premier League",
          season: 1,
          participant_ids: ["team-1", "team-2"],
          fixtures: [makeFixture()],
          standings: [
            {
              team_id: "team-1",
              played: 1,
              won: 1,
              drawn: 0,
              lost: 0,
              goals_for: 2,
              goals_against: 1,
              points: 3,
            },
            {
              team_id: "team-2",
              played: 1,
              won: 0,
              drawn: 0,
              lost: 1,
              goals_for: 1,
              goals_against: 2,
              points: 0,
            },
          ],
        },
      ]
    : [];

  return {
    // The season is under way, so the standings are live.
    season_context: createSeasonContext({ phase: "InSeason", season_start: "2026-08-01" }),
    clock: { current_date: "2026-08-10T00:00:00Z", start_date: "2026-07-01T00:00:00Z" },
    manager: {
      display_name: "Jane Doe",
      id: "manager-1",
      first_name: "Jane",
      last_name: "Doe",
      date_of_birth: "1980-01-01",
      nationality: "GB",
      reputation: 50,
      satisfaction: 50,
      fan_approval: 50,
      team_id: "team-1",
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
    teams: [makeTeam(), makeTeam({ id: "team-2", name: "Beta FC", short_name: "BET" })],
    players: [],
    staff: [],
    messages: [],
    news: [],
    league: withCompetition
      ? {
          id: "league-1",
          name: "Premier League",
          season: 1,
          fixtures: [makeFixture()],
          standings: [],
        }
      : null,
    competitions: competition,
    active_competition_ids: withCompetition ? ["league-1"] : [],
    scouting_assignments: [],
    board_objectives: [],
  };
}

// ─── Tests ──────────────────────────────────────────────────────────────────

describe("ScheduleTab", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Element.prototype.scrollIntoView = vi.fn();
    mockedInvoke.mockResolvedValue(makeSlice());
  });

  it("renders the empty state when there are no competitions", () => {
    render(<ScheduleTab gameState={makeGameState(false)} onSelectTeam={vi.fn()} />);
    openCalendar();
    expect(screen.getByText("No league")).toBeInTheDocument();
    // No invoke call if there are no competitions.
    expect(mockedInvoke).not.toHaveBeenCalled();
  });

  it("fetches the schedule slice on mount and shows upcoming fixture", async () => {
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();
    await waitFor(() => {
      expect(screen.getByTestId("schedule-fixture-fix-1")).toBeInTheDocument();
    });
    expect(mockedInvoke).toHaveBeenCalledWith("get_schedule", {
      query: { competition_id: "league-1" },
    });
  });

  /**
   * Given the backend fails unexpectedly while the schedule is being read
   * When the tab shows the failure
   * Then it says the information could not be loaded, not that an action may have gone through.
   */
  it("describes a failed schedule read as a read, not as an unconfirmed action", async () => {
    const spy = vi.spyOn(console, "error").mockImplementation(() => {});
    mockedInvoke.mockRejectedValue(new Error("database is locked"));
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();
    expect(await screen.findByText("errors.unexpectedRead")).toBeInTheDocument();
    expect(screen.queryByText("errors.unexpected")).not.toBeInTheDocument();
    spy.mockRestore();
  });

  it("names the date a moved fixture was first scheduled for, and only on moved fixtures", async () => {
    const moved = { ...makeGroup().fixtures[0], id: "moved", rescheduled_from: "2026-09-02" };
    const unmoved = { ...makeGroup().fixtures[0], id: "unmoved", rescheduled_from: null };
    mockedInvoke.mockResolvedValue(
      makeSlice({ upcoming_groups: [makeGroup({ fixtures: [moved, unmoved] })] }),
    );
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();
    await waitFor(() => {
      expect(screen.getByTestId("schedule-fixture-moved")).toBeInTheDocument();
    });
    expect(screen.getByTestId("moved-from-moved")).toHaveTextContent(
      `Moved from ${formatMatchDate("2026-09-02")}`,
    );
    expect(screen.queryByTestId("moved-from-unmoved")).not.toBeInTheDocument();
  });

  it("marks the next user match group with a badge", async () => {
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();
    await waitFor(() => {
      expect(screen.getByText("Next match")).toBeInTheDocument();
    });
  });

  it("labels a friendly group as 'Friendly' instead of the league name", async () => {
    const slice = makeSlice({
      upcoming_groups: [
        makeGroup({
          key: "g-friendly",
          competition: "Friendly",
          matchday: 0,
          fixtures: [
            {
              id: "fix-friendly",
              matchday: 0,
              date: "2026-09-05",
              home_team_id: "team-1",
              home_team_name: "Alpha FC",
              away_team_id: "team-2",
              away_team_name: "Beta FC",
              competition: "Friendly",
              competition_id: "friendly-1",
              status: "Scheduled",
              result: null,
            },
          ],
        }),
      ],
    });
    mockedInvoke.mockResolvedValue(slice);

    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();

    await waitFor(() => {
      expect(screen.getByText(`Friendly – ${formatMatchDate("2026-09-05")}`)).toBeInTheDocument();
    });
    expect(screen.queryByText(/Premier League/)).not.toBeInTheDocument();
  });

  it("uses the translated competition name for a cup group header", async () => {
    const state = makeGameState(true);
    const competition = state.competitions?.[0];
    if (!competition) throw new Error("expected a competition");
    competition.name = "2026 World Cup";
    competition.name_key = "tournaments.competitions.worldCup";
    competition.season = 2026;
    mockedInvoke.mockResolvedValue(
      makeSlice({
        competition_name: "2026 World Cup",
        upcoming_groups: [makeGroup({ competition: "InternationalNation" })],
      }),
    );

    render(<ScheduleTab gameState={state} onSelectTeam={vi.fn()} />);
    openCalendar();

    await waitFor(() => {
      expect(
        screen.getByText(`Copa do Mundo 2026 – ${formatMatchDate("2026-09-05")}`),
      ).toBeInTheDocument();
    });
  });

  it("fixtures view shows all fixture rows from the slice", async () => {
    const slice = makeSlice({
      upcoming_groups: [
        makeGroup({
          key: "g1",
          fixtures: [
            {
              id: "fix-upcoming",
              matchday: 1,
              date: "2026-09-05",
              home_team_id: "team-1",
              home_team_name: "Alpha FC",
              away_team_id: "team-2",
              away_team_name: "Beta FC",
              competition: "League",
              competition_id: "league-1",
              status: "Scheduled",
              result: null,
            },
          ],
        }),
      ],
      past_groups: [
        makeGroup({
          key: "g0",
          date: "2026-08-01",
          fixtures: [
            {
              id: "fix-past",
              matchday: 0,
              date: "2026-08-01",
              home_team_id: "team-2",
              home_team_name: "Beta FC",
              away_team_id: "team-1",
              away_team_name: "Alpha FC",
              competition: "League",
              competition_id: "league-1",
              status: "Completed",
              result: { home_goals: 1, away_goals: 2 },
            },
          ],
        }),
      ],
    });
    mockedInvoke.mockResolvedValue(slice);

    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();
    fireEvent.click(screen.getByRole("button", { name: /Fixtures/i }));

    await waitFor(() => {
      expect(screen.getByTestId("schedule-fixture-fix-upcoming")).toBeInTheDocument();
      expect(screen.getByTestId("schedule-fixture-fix-past")).toBeInTheDocument();
    });
  });

  it("calendar view offers context menu actions for fixture teams", async () => {
    const onSelectTeam = vi.fn();
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={onSelectTeam} />);
    openCalendar();

    await waitFor(() => {
      expect(screen.getByTestId("schedule-fixture-fix-1")).toBeInTheDocument();
    });

    fireEvent.contextMenu(screen.getByTestId("schedule-fixture-fix-1"));
    fireEvent.click(screen.getByRole("menuitem", { name: /View team: Beta FC/i }));
    expect(onSelectTeam).toHaveBeenCalledWith("team-2");
  });

  it("switches to standings and lets the user click a team", async () => {
    const onSelectTeam = vi.fn();
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={onSelectTeam} />);
    openCalendar();

    fireEvent.click(screen.getByRole("button", { name: /Standings/i }));
    await waitFor(() => {
      expect(screen.getByTestId("schedule-standings-row-team-2")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByText("Beta FC"));
    expect(onSelectTeam).toHaveBeenCalledWith("team-2");
  });

  it("marks promotion and relegation zones in standings", async () => {
    const state = makeGameState(true);
    const standing = (teamId: string, points: number) => ({
      team_id: teamId,
      played: 3,
      won: points / 3,
      drawn: 0,
      lost: 3 - points / 3,
      goals_for: points,
      goals_against: 3,
      points,
    });
    state.competitions = [
      {
        id: "eng-1",
        name: "First Division",
        season: 1,
        country_id: "ENG",
        priority: 0,
        participant_ids: ["team-1", "team-2", "team-3", "team-4"],
        fixtures: [],
        standings: [
          standing("team-1", 9),
          standing("team-2", 6),
          standing("team-3", 3),
          standing("team-4", 0),
        ],
      },
      {
        id: "eng-2",
        name: "Second Division",
        season: 1,
        country_id: "ENG",
        priority: 1,
        participant_ids: ["team-5", "team-6", "team-7", "team-8"],
        fixtures: [],
        standings: [],
      },
    ];
    state.active_competition_ids = ["eng-1", "eng-2"];

    render(<ScheduleTab gameState={state} onSelectTeam={vi.fn()} />);
    openCalendar();
    fireEvent.click(screen.getByRole("button", { name: /Standings/i }));

    await waitFor(() => {
      expect(screen.getByTestId("standings-relegation-team-4")).toBeInTheDocument();
    });
    expect(screen.queryByTestId("standings-relegation-team-3")).not.toBeInTheDocument();
    expect(screen.queryByTestId("standings-promotion-team-1")).not.toBeInTheDocument();
    expect(screen.getByText("Relegation")).toBeInTheDocument();
  });

  it("calendar shows past groups with load-more when there are many", async () => {
    const pastGroups: MatchdayGroup[] = Array.from({ length: 7 }, (_, i) => ({
      key: `past-${i}`,
      date: `2026-08-${String(i + 1).padStart(2, "0")}`,
      matchday: i + 1,
      competition: "League",
      is_next_user_match: false,
      fixtures: [
        {
          id: `fix-past-${i}`,
          matchday: i + 1,
          date: `2026-08-${String(i + 1).padStart(2, "0")}`,
          home_team_id: "team-1",
          home_team_name: "Alpha FC",
          away_team_id: "team-2",
          away_team_name: "Beta FC",
          competition: "League",
          competition_id: "league-1",
          status: "Completed",
          result: { home_goals: 1, away_goals: 0 },
        },
      ],
    }));
    mockedInvoke.mockResolvedValue(makeSlice({ upcoming_groups: [], past_groups: pastGroups }));

    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();

    // First page of past groups (4) visible, more not visible yet.
    await waitFor(() => {
      expect(screen.getByTestId("schedule-fixture-fix-past-0")).toBeInTheDocument();
    });
    expect(screen.getByTestId("schedule-fixture-fix-past-3")).toBeInTheDocument();
    expect(screen.queryByTestId("schedule-fixture-fix-past-4")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Load more/i }));
    expect(screen.getByTestId("schedule-fixture-fix-past-4")).toBeInTheDocument();
    expect(screen.getByTestId("schedule-fixture-fix-past-6")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Load more/i })).not.toBeInTheDocument();
  });

  it("competition switcher triggers a new fetch", async () => {
    const state = makeGameState(true);
    state.competitions = [
      {
        id: "eng-1",
        name: "England First Division",
        season: 1,
        participant_ids: ["team-1", "team-2"],
        fixtures: [],
        standings: [],
      },
      {
        id: "bra-1",
        name: "Brazil First Division",
        season: 1,
        participant_ids: ["team-3", "team-4"],
        fixtures: [],
        standings: [],
      },
    ];
    state.active_competition_ids = ["eng-1", "bra-1"];

    render(<ScheduleTab gameState={state} onSelectTeam={vi.fn()} />);
    openCalendar();

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("get_schedule", {
        query: { competition_id: "eng-1" },
      });
    });

    await act(async () => {
      fireEvent.click(screen.getByRole("combobox"));
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("option", { name: "Brazil First Division" }));
    });

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("get_schedule", {
        query: { competition_id: "bra-1" },
      });
    });
  });

  it("hides the international toggle when there are no national-team fixtures", () => {
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();
    expect(screen.queryByRole("button", { name: /International/i })).not.toBeInTheDocument();
  });

  it("scrolls to the group card when a calendar day with fixtures is clicked", async () => {
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();

    // Wait for the slice to load so the group card div is in the DOM and its ref registered.
    await waitFor(() => {
      expect(screen.getByTestId("schedule-fixture-fix-1")).toBeInTheDocument();
    });

    // The calendar opens on 2026-09 (focusDate = next_user_match_date = "2026-09-05").
    // The group card registers its ref at group.date = "2026-09-05".
    fireEvent.click(screen.getByTestId("calendar-day-2026-09-05"));

    expect(Element.prototype.scrollIntoView).toHaveBeenCalledWith({
      behavior: "smooth",
      block: "start",
    });
  });

  it("auto-scrolls to next user fixture on load when mid-season past groups exist", async () => {
    const slice = makeSlice({
      past_groups: [
        makeGroup({
          key: "g-past",
          date: "2026-08-01",
          matchday: 0,
          fixtures: [
            {
              id: "fix-past",
              matchday: 0,
              date: "2026-08-01",
              home_team_id: "team-2",
              home_team_name: "Beta FC",
              away_team_id: "team-1",
              away_team_name: "Alpha FC",
              competition: "League",
              competition_id: "league-1",
              status: "Completed",
              result: { home_goals: 1, away_goals: 2 },
            },
          ],
        }),
      ],
      upcoming_groups: [makeGroup({ is_next_user_match: true })],
      next_user_match_date: "2026-09-05",
    });
    mockedInvoke.mockResolvedValue(slice);

    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();

    // Wait for upcoming fixture group to be in the DOM so its ref is registered.
    await waitFor(() => {
      expect(screen.getByTestId("schedule-fixture-fix-1")).toBeInTheDocument();
    });

    // The auto-scroll fires after a 50ms timeout; waitFor retries until scrollIntoView is called.
    await waitFor(() => {
      expect(Element.prototype.scrollIntoView).toHaveBeenCalledWith({
        behavior: "smooth",
        block: "start",
      });
    });
  });

  it("shows national-team fixtures and call-ups in the international view", async () => {
    const state = makeGameState(true);
    state.players = [
      { id: "p1", match_name: "Called Up", team_id: "team-1" } as GameStateData["players"][number],
    ];
    state.national_teams = [
      {
        id: "nt-eng",
        name: "England",
        football_nation: "EN",
        squad_player_ids: ["p1"],
        reputation: 80,
        fixtures: [
          makeFixture({
            id: "int-fix-1",
            competition: "InternationalNation",
            home_team_id: "nt-eng",
            away_team_id: "nt-esp",
            status: "Scheduled",
            result: null,
          }),
        ],
      },
    ] as GameStateData["national_teams"];

    render(<ScheduleTab gameState={state} onSelectTeam={vi.fn()} />);
    openCalendar();
    fireEvent.click(screen.getByRole("button", { name: /International/i }));

    expect(screen.getByTestId("schedule-callup-p1")).toBeInTheDocument();
    expect(screen.getByTestId("schedule-international-int-fix-1")).toBeInTheDocument();
  });

  /**
   * Given a completed user fixture with a stored M12 replay
   * When the manager chooses Review match then returns
   * Then only the persisted replay is loaded and the schedule remains unchanged.
   */
  it("opens and closes a stored replay without starting another simulation", async () => {
    const completedFixture = {
      ...makeGroup().fixtures[0],
      id: "replay-1",
      status: "Completed",
      result: { home_goals: 2, away_goals: 1 },
    };
    const schedule = makeSlice({
      upcoming_groups: [],
      past_groups: [makeGroup({ fixtures: [completedFixture] })],
    });
    mockedInvoke.mockImplementation((command) =>
      command === "list_match_replays"
        ? Promise.resolve(REPLAYS)
        : command === "get_schedule"
          ? Promise.resolve(schedule)
          : Promise.resolve({ replay_json: "stored-replay" }),
    );
    const onSelectTeam = vi.fn();
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={onSelectTeam} />);
    openCalendar();

    fireEvent.click(await screen.findByRole("button", { name: "match.reviewMatch" }));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("load_spatial_replay", {
        competitionId: "league-1",
        fixtureId: "replay-1",
      });
      expect(screen.getByTestId("historical-m12-viewer")).toHaveTextContent("stored-replay");
    });
    // The scoreboard and the feed are named from the game's clubs and players, not "Home"/"Away".
    expect(screen.getByTestId("historical-m12-viewer")).toHaveAttribute(
      "data-teams",
      "Alpha FC|Beta FC",
    );
    expect(mockedInvoke).not.toHaveBeenCalledWith("simulate_spatial_match");
    expect(mockedInvoke).not.toHaveBeenCalledWith("prepare_spatial_replay");

    fireEvent.click(screen.getByTestId("historical-m12-back"));
    expect(await screen.findByTestId("schedule-fixture-replay-1")).toBeInTheDocument();
    expect(onSelectTeam).not.toHaveBeenCalled();
  });

  /** Given a replay dropped since the calendar was read, when it is requested, then the schedule says it is no longer kept (not that a file is corrupt). */
  it("explains a replay that was dropped after the calendar was read", async () => {
    const completedFixture = {
      ...makeGroup().fixtures[0],
      id: "missing-replay",
      status: "Completed",
      result: { home_goals: 0, away_goals: 0 },
    };
    const schedule = makeSlice({
      upcoming_groups: [],
      past_groups: [makeGroup({ fixtures: [completedFixture] })],
    });
    mockedInvoke.mockImplementation((command) =>
      command === "list_match_replays"
        ? Promise.resolve(REPLAYS)
        : command === "get_schedule"
          ? Promise.resolve(schedule)
          : Promise.resolve(null),
    );
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();

    fireEvent.click(await screen.findByRole("button", { name: "match.reviewMatch" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("schedule.replay.expired");
  });

  /** Given a slow replay read, when Review match is clicked repeatedly, then the Tauri load command is sent once. */
  it("blocks duplicate historical replay loads while the replay is loading", async () => {
    const completedFixture = {
      ...makeGroup().fixtures[0],
      id: "slow-replay",
      status: "Completed",
      result: { home_goals: 1, away_goals: 0 },
    };
    const load = deferred<{ replay_json: string } | null>();
    const schedule = makeSlice({
      upcoming_groups: [],
      past_groups: [makeGroup({ fixtures: [completedFixture] })],
    });
    mockedInvoke.mockImplementation((command) =>
      command === "list_match_replays"
        ? Promise.resolve(REPLAYS)
        : command === "get_schedule"
          ? Promise.resolve(schedule)
          : load.promise,
    );
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();

    const reviewButton = await screen.findByRole("button", { name: "match.reviewMatch" });
    fireEvent.click(reviewButton);
    fireEvent.click(reviewButton);
    expect(reviewButton).toBeDisabled();
    expect(reviewButton).toHaveTextContent("dashboard.loading");
    expect(
      mockedInvoke.mock.calls.filter(([command]) => command === "load_spatial_replay"),
    ).toHaveLength(1);

    await act(async () => {
      load.resolve({ replay_json: "slow-stored-replay" });
      await Promise.resolve();
    });
    expect(await screen.findByTestId("historical-m12-viewer")).toHaveTextContent(
      "slow-stored-replay",
    );
  });

  /** Given Tauri cannot read a historical replay, when Review match is selected, then the error is visible without mutating the career. */
  it("keeps the calendar visible when historical replay loading fails", async () => {
    const completedFixture = {
      ...makeGroup().fixtures[0],
      id: "broken-replay",
      status: "Completed",
      result: { home_goals: 4, away_goals: 3 },
    };
    const schedule = makeSlice({
      upcoming_groups: [],
      past_groups: [makeGroup({ fixtures: [completedFixture] })],
    });
    mockedInvoke.mockImplementation((command) =>
      command === "list_match_replays"
        ? Promise.resolve(REPLAYS)
        : command === "get_schedule"
          ? Promise.resolve(schedule)
          : command === "get_user_schedule"
            ? Promise.resolve(null)
            : Promise.reject(new Error("database error")),
    );
    render(<ScheduleTab gameState={makeGameState(true)} onSelectTeam={vi.fn()} />);
    openCalendar();

    fireEvent.click(await screen.findByRole("button", { name: "match.reviewMatch" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("match.replayUnavailable");
    expect(screen.getByTestId("schedule-fixture-broken-replay")).toBeInTheDocument();
  });

  /**
   * Given completed user fixtures in different competitions
   * When the manager selects the second competition and reviews its match
   * Then the stored replay is read with that competition's stable identifier.
   */
  it("loads a historical replay from the selected competition", async () => {
    const state = makeGameState(true);
    const primaryCompetition = state.competitions?.[0];
    if (!primaryCompetition) throw new Error("expected the primary competition");
    state.competitions = [
      primaryCompetition,
      {
        id: "cup-1",
        name: "National Cup",
        season: 1,
        participant_ids: ["team-1", "team-2"],
        fixtures: [],
        standings: [],
      },
    ];
    state.active_competition_ids = ["league-1", "cup-1"];
    const cupFixture = {
      ...makeGroup().fixtures[0],
      id: "cup-replay",
      competition: "Cup" as const,
      competition_id: "cup-1",
      status: "Completed",
      result: { home_goals: 1, away_goals: 1 },
    };
    mockedInvoke.mockImplementation((command, args) => {
      if (command === "get_schedule") {
        const competitionId = (args as { query: { competition_id: string } }).query.competition_id;
        return Promise.resolve(
          competitionId === "cup-1"
            ? makeSlice({
                competition_id: "cup-1",
                competition_name: "National Cup",
                upcoming_groups: [],
                past_groups: [makeGroup({ competition: "Cup", fixtures: [cupFixture] })],
              })
            : makeSlice(),
        );
      }
      if (command === "list_match_replays") return Promise.resolve(REPLAYS);
      return Promise.resolve({ replay_json: "cup-stored-replay" });
    });
    render(<ScheduleTab gameState={state} onSelectTeam={vi.fn()} />);
    openCalendar();

    const competitionSelect = await screen.findByRole("combobox", { name: "common.competition" });
    fireEvent.click(competitionSelect);
    fireEvent.click(await screen.findByRole("option", { name: "National Cup" }));
    fireEvent.click(await screen.findByRole("button", { name: "match.reviewMatch" }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith("load_spatial_replay", {
        competitionId: "cup-1",
        fixtureId: "cup-replay",
      });
    });
  });
});
