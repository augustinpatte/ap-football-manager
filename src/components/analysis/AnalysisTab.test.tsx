import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  type ComparedPlayer,
  comparePlayers,
  getMatchAnalysis,
  getOpponentReport,
  type OpponentReport,
  getPlayerStatistics,
  type PlayerRow,
  type PlayerStatistics,
} from "../../services/analysisService";
import { saveExport } from "../../services/exportService";
import {
  type Detail,
  getTeamAnalysis,
  type Summary,
  type TeamAnalysis,
} from "../../services/teamAnalysisService";
import type { GameStateData } from "../../store/gameStore";
import AnalysisTab from "./AnalysisTab";

vi.mock("../../services/teamAnalysisService", () => ({ getTeamAnalysis: vi.fn() }));
vi.mock("../../services/analysisService", () => ({
  getMatchAnalysis: vi.fn(),
  getPlayerStatistics: vi.fn(),
  getOpponentReport: vi.fn(),
  comparePlayers: vi.fn(),
}));
vi.mock("../../services/exportService", () => ({ saveExport: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: Record<string, string | number>) =>
      options && Object.keys(options).length > 0
        ? `${key}|${Object.entries(options)
            .map(([k, v]) => `${k}=${v}`)
            .join(",")}`
        : key,
    i18n: { language: "en" },
  }),
}));
// The chart is drawn by a library that needs layout jsdom does not have; its table is what is read.
vi.mock("recharts", async () => {
  const real = await vi.importActual<typeof import("recharts")>("recharts");
  return {
    ...real,
    ResponsiveContainer: ({ children }: { children: React.ReactNode }) => <div>{children}</div>,
  };
});

const game = {
  manager: { team_id: "mine" },
  teams: [
    { id: "mine", name: "Bayern" },
    { id: "rival", name: "Dortmund" },
  ],
  competitions: [{ id: "L1", name: "Bundesliga", participant_ids: ["mine", "rival"] }],
  players: [],
  clock: { current_date: "2026-09-10" },
} as unknown as GameStateData;

const detail = (measured: number): Detail => ({
  measuredMatches: measured,
  shots: measured * 12,
  shotsOnTarget: measured * 5,
  goalsInMeasured: measured,
  passesCompleted: measured * 400,
  passesAttempted: measured * 500,
  goalsPerMeasuredMatch: measured === 0 ? null : 1,
  tacklesPerMatch: null,
  interceptionsPerMatch: null,
  tacklesWon: 0,
  tackleMatches: measured,
  interceptions: 0,
  shotsPerMatch: measured === 0 ? null : 12,
  conversion: measured === 0 ? null : 0.083,
  accuracy: measured === 0 ? null : 0.417,
  possession: measured === 0 ? null : 56.5,
  passAccuracy: measured === 0 ? null : 80,
});

const summary = (played: number, measured: number): Summary => ({
  played,
  wins: 3,
  draws: 1,
  losses: 1,
  goalsFor: 9,
  goalsAgainst: 4,
  cleanSheets: 2,
  goalsForPerMatch: 1.8,
  goalsAgainstPerMatch: 0.8,
  leaguePlayed: played,
  leaguePoints: 10,
  pointsPerLeagueMatch: 2,
  detail: detail(measured),
});

const analysis = (over: Partial<TeamAnalysis> = {}): TeamAnalysis => ({
  teamId: "mine",
  season: 2026,
  seasonsAvailable: [2026, 2025],
  competitions: [{ competitionId: "L1", kind: "league", matches: 5 }],
  unidentifiedMatches: 0,
  matches: [
    {
      fixtureId: "f2",
      season: 2026,
      date: "2026-09-08",
      competition: "League",
      competitionId: "L1",
      home: false,
      opponentId: "rival",
      goalsFor: 1,
      goalsAgainst: 1,
      outcome: "draw",
      points: 1,
      measured: false,
      shots: null,
      shotsOnTarget: null,
      possession: null,
    },
    {
      fixtureId: "f1",
      season: 2026,
      date: "2026-09-01",
      competition: "League",
      competitionId: "L1",
      home: true,
      opponentId: "rival",
      goalsFor: 3,
      goalsAgainst: 0,
      outcome: "win",
      points: 3,
      measured: true,
      shots: 14,
      shotsOnTarget: 6,
      possession: 61,
    },
  ],
  summary: summary(5, 3),
  home: summary(3, 2),
  away: summary(2, 1),
  trend: [],
  standing: null,
  noStanding: "tooFewMatches",
  ...over,
});

describe("AnalysisTab", () => {
  beforeEach(() => {
    vi.mocked(getTeamAnalysis).mockReset();
    vi.mocked(getPlayerStatistics).mockReset();
    vi.mocked(getOpponentReport).mockReset();
    vi.mocked(saveExport).mockReset();
  });

  /** Given an answer in which three of five matches were measured
   *  Then the measured figures say over how many, and a match the engine did not measure shows
   *  "not measured", not a zero. */
  it("says how much was measured and never shows an unmeasured match as zero", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    render(<AnalysisTab gameState={game} />);
    expect(
      await screen.findByText("analysis.detail.coverage|measured=3,played=5"),
    ).toBeInTheDocument();
    const rows = within(
      screen.getByRole("region", { name: "analysis.matches.title" }),
    ).getAllByRole("row");
    // rows[0] is the header; the newest match (not measured) is first, the measured one second.
    expect(within(rows[1]).getAllByText("analysis.notMeasured")).toHaveLength(2);
    expect(within(rows[2]).getByText("14")).toBeInTheDocument();
  });

  /** Given a selection in which nothing was measured, then the card says so and shows no rate. */
  it("shows no rate when nothing was measured", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(
      analysis({ summary: summary(2, 0), home: summary(1, 0), away: summary(1, 0) }),
    );
    render(<AnalysisTab gameState={game} />);
    expect(await screen.findByText("analysis.detail.none")).toBeInTheDocument();
    expect(screen.queryByText("analysis.detail.shotsPerMatch")).not.toBeInTheDocument();
  });

  /** Given an answer with no standing, then the reason is stated; given one with, the cohort rule is. */
  it("states why there is no standing, and what a standing compares", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis({ noStanding: "scopeMixed" }));
    const { unmount } = render(<AnalysisTab gameState={game} />);
    expect(await screen.findByText(/analysis\.standing\.no\.scopeMixed/)).toBeInTheDocument();
    unmount();
    vi.mocked(getTeamAnalysis).mockResolvedValue(
      analysis({
        noStanding: null,
        standing: {
          cohort: { worldwide: false, kind: "league", competitionId: "L1" },
          clubs: [],
          minMatches: 5,
          ranks: [
            {
              metric: "goalsForPerMatch",
              value: 1.8,
              rank: 2,
              of: 18,
              direction: "higherIsBetter",
            },
          ],
        },
      }),
    );
    render(<AnalysisTab gameState={game} />);
    expect(await screen.findByText("analysis.standing.of|rank=2,of=18")).toBeInTheDocument();
    expect(
      screen.getByText(
        /analysis\.standing\.within\|competition=Bundesliga analysis\.standing\.cohort\|min=5/,
      ),
    ).toBeInTheDocument();
  });

  /** Given a filter changed, then the backend is asked the new question and the old answer is gone. */
  it("asks again with the new selection when a filter changes", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    render(<AnalysisTab gameState={game} />);
    await screen.findByText("analysis.results.title");
    expect(getTeamAnalysis).toHaveBeenLastCalledWith(
      expect.objectContaining({ teamId: "mine", competition: "league", venue: "any" }),
    );
    fireEvent.click(screen.getByRole("combobox", { name: "analysis.venue.label" }));
    fireEvent.click(await screen.findByRole("option", { name: "analysis.venue.away" }));
    await waitFor(() =>
      expect(getTeamAnalysis).toHaveBeenLastCalledWith(
        expect.objectContaining({ venue: "away", teamId: "mine" }),
      ),
    );
  });

  /** Given an opponent in the match list, then it leads to that club. */
  it("opens an opponent's club from the match list", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    const onSelectTeam = vi.fn();
    render(<AnalysisTab gameState={game} onSelectTeam={onSelectTeam} />);
    const buttons = await screen.findAllByRole("button", { name: "Dortmund" });
    fireEvent.click(buttons[0]);
    expect(onSelectTeam).toHaveBeenCalledWith("rival");
  });

  /** Given a club with no recorded match, then it is told so, not shown an empty table. */
  it("says a club with no recorded match has nothing to analyse", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(null);
    render(<AnalysisTab gameState={game} />);
    expect(await screen.findByText("analysis.empty")).toBeInTheDocument();
  });

  /** Given a failing backend, then the failure is announced. */
  it("announces a failure", async () => {
    vi.mocked(getTeamAnalysis).mockRejectedValue(new Error("boom"));
    render(<AnalysisTab gameState={game} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("analysis.failed");
  });

  /** Given a match in the list, when its result is pressed, then its analysis is read and shown. */
  it("opens the analysis of a match from its row", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    vi.mocked(getMatchAnalysis).mockResolvedValue(null);
    render(<AnalysisTab gameState={game} />);
    fireEvent.click(
      await screen.findByRole("button", { name: /analysis\.matches\.openReport.*score=3–0/ }),
    );
    const dialog = await screen.findByRole("dialog");
    expect(getMatchAnalysis).toHaveBeenCalledWith("f1");
    expect(await within(dialog).findByText("analysis.match.none")).toBeInTheDocument();
  });

  /** Given the worldwide benchmark chosen, then the backend is asked for it and the screen says
   *  who is compared. */
  it("asks for the worldwide benchmark and names it", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    render(<AnalysisTab gameState={game} />);
    await screen.findByText("analysis.results.title");
    vi.mocked(getTeamAnalysis).mockResolvedValue(
      analysis({
        noStanding: null,
        standing: {
          cohort: { worldwide: true, kind: "league", competitionId: null },
          clubs: [],
          minMatches: 5,
          ranks: [
            { metric: "possession", value: 55, rank: 3, of: 400, direction: "higherIsBetter" },
          ],
        },
      }),
    );
    fireEvent.click(screen.getByRole("combobox", { name: "analysis.benchmark.label" }));
    fireEvent.click(await screen.findByRole("option", { name: "analysis.benchmark.worldwide" }));
    expect(
      await screen.findByText(/analysis\.standing\.worldwide\|kind=analysis\.competition\.league/),
    ).toBeInTheDocument();
    expect(getTeamAnalysis).toHaveBeenLastCalledWith(
      expect.objectContaining({ benchmark: "worldwide" }),
    );
  });

  /** Given the export of the team screen saved, then it carries the figures on screen and the
   *  choices they were read under. */
  it("exports what the screen shows", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    vi.mocked(saveExport).mockResolvedValue(true);
    render(<AnalysisTab gameState={game} />);
    fireEvent.click(await screen.findByRole("button", { name: "export.saveCsv" }));
    await screen.findByText("export.saved");
    const [name, csv] = vi.mocked(saveExport).mock.calls[0];
    expect(name).toMatch(/^Bayern.*2026\.csv$/);
    expect(csv).toContain("analysis.competition.league · analysis.venue.any");
    expect(csv).toContain("2026-09-01,Dortmund,analysis.venue.home,3–0,Bundesliga,14,61");
    // An unmeasured match leaves its figures blank rather than zero.
    expect(csv).toContain("2026-09-08,Dortmund,analysis.venue.away,1–1,Bundesliga,,");
  });

  const row = (over: Partial<PlayerRow> = {}): PlayerRow => ({
    playerId: "p1",
    name: "Kane",
    position: "forward",
    retired: false,
    teamIds: ["mine"],
    appearances: 5,
    minutes: 450,
    ratedMatches: 5,
    averageRating: 7.4,
    goals: 6,
    assists: 2,
    detailMinutes: 0,
    tackleMinutes: 0,
    foulsCommitted: null,
    shotsOnTargetPer90: null,
    foulsPer90: null,
    shots: null,
    shotsOnTarget: null,
    passesCompleted: null,
    passesAttempted: null,
    passAccuracy: null,
    passFamily: null,
    passSplit: [],
    tacklesWon: null,
    interceptions: null,
    goalsPer90: 1.2,
    assistsPer90: 0.4,
    shotsPer90: null,
    tacklesPer90: null,
    interceptionsPer90: null,
    cleanSheets: null,
    recentRatings: [7, 8],
    percentiles: [{ metric: "goalsPer90", value: 1.2, percentile: 96, peers: 12 }],
    ...over,
  });

  const table = (rows: PlayerRow[]): PlayerStatistics => ({
    season: 2026,
    seasonsAvailable: [2026],
    rows,
    total: rows.length,
    matches: 5,
    measuredMatches: 0,
    cohort: { worldwide: false, kind: "league", competitionId: "L1" },
    noCohort: null,
    per90MinMinutes: 270,
    percentileMinMinutes: 450,
  });

  /** Given the players section, then unmeasured figures read as such, a row opens its percentiles,
   *  and a column header asks the backend to sort by it. */
  it("shows the players' table, its details and its sorting", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    vi.mocked(getPlayerStatistics).mockResolvedValue(table([row()]));
    const onSelectPlayer = vi.fn();
    render(<AnalysisTab gameState={game} onSelectPlayer={onSelectPlayer} />);
    fireEvent.click(screen.getByRole("tab", { name: "analysis.section.players" }));
    const region = await screen.findByRole("region", { name: "analysis.players.title" });
    // Unmeasured cells read as not recorded, never as a zero.
    expect(within(region).getAllByText("match.statNotRecorded").length).toBeGreaterThan(3);
    fireEvent.click(within(region).getByRole("button", { name: "Kane" }));
    expect(onSelectPlayer).toHaveBeenCalledWith("p1");
    fireEvent.click(
      within(region).getByRole("button", { name: "analysis.players.details|player=Kane" }),
    );
    expect(within(region).getByText(/percentile=96,peers=12/)).toBeInTheDocument();
    fireEvent.click(within(region).getByRole("button", { name: "analysis.players.column.goals" }));
    await waitFor(() =>
      expect(getPlayerStatistics).toHaveBeenCalledWith(
        expect.objectContaining({ sort: "goals", ascending: false, offset: 0 }),
      ),
    );
  });

  /** Given no next opponent, then the section says so instead of showing an empty report. */
  it("says when there is no opponent to report on", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    vi.mocked(getOpponentReport).mockResolvedValue(null);
    render(<AnalysisTab gameState={game} />);
    fireEvent.click(screen.getByRole("tab", { name: "analysis.section.opponent" }));
    expect(await screen.findByText("analysis.opponent.none")).toBeInTheDocument();
    expect(getOpponentReport).toHaveBeenCalledWith(undefined);
  });

  /** Given an opponent little is recorded about, then the screen offers scouting and goes there. */
  it("offers scouting when too little is recorded", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    const summaryOfNone = summary(1, 0);
    vi.mocked(getOpponentReport).mockResolvedValue({
      teamId: "rival",
      fixture: null,
      asOf: "2026-09-10",
      form: [],
      season: summaryOfNone,
      home: summaryOfNone,
      away: summaryOfNone,
      league: null,
      formation: "4-4-2",
      playStyle: "Balanced",
      ranks: [],
      strengths: [],
      weaknesses: [],
      lateGoalsFor: 0,
      lateGoalsAgainst: 0,
      timelines: 0,
      dangers: [],
      suggestions: [
        { kind: "suggestion", key: "littleRecorded", params: { matches: "1" }, sample: null },
      ],
    });
    const onNavigate = vi.fn();
    render(<AnalysisTab gameState={game} onNavigate={onNavigate} />);
    fireEvent.click(screen.getByRole("tab", { name: "analysis.section.opponent" }));
    fireEvent.click(await screen.findByRole("button", { name: "analysis.opponent.openScouting" }));
    expect(onNavigate).toHaveBeenCalledWith("Scouting");
  });

  /** Given a match analysis opened from the list, then the tactics are one press away. */
  it("leads from a match analysis to the tactics", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    vi.mocked(getMatchAnalysis).mockResolvedValue(null);
    const onNavigate = vi.fn();
    render(<AnalysisTab gameState={game} onNavigate={onNavigate} />);
    fireEvent.click(
      await screen.findByRole("button", { name: /analysis\.matches\.openReport.*score=3–0/ }),
    );
    fireEvent.click(await screen.findByRole("button", { name: "analysis.match.openTactics" }));
    expect(onNavigate).toHaveBeenCalledWith("Tactics");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
  /** Given measured tackles and interceptions, then the screen lists both. */
  it("shows tackles and interceptions per match", async () => {
    const measured = summary(5, 3);
    vi.mocked(getTeamAnalysis).mockResolvedValue(
      analysis({
        summary: {
          ...measured,
          detail: { ...measured.detail, tacklesPerMatch: 14.5, interceptionsPerMatch: 9 },
        },
      }),
    );
    render(<AnalysisTab gameState={game} />);
    const tackles = await screen.findByText("analysis.detail.tacklesPerMatch");
    expect(tackles.nextElementSibling).toHaveTextContent("14.5");
    expect(
      screen.getByText("analysis.detail.interceptionsPerMatch").nextElementSibling,
    ).toHaveTextContent("9");
  });

  const report = (over: Partial<OpponentReport> = {}): OpponentReport => ({
    teamId: "rival",
    fixture: null,
    asOf: "2026-09-10",
    form: [],
    season: summary(6, 6),
    home: summary(3, 3),
    away: summary(3, 3),
    league: null,
    formation: "4-4-2",
    playStyle: "Balanced",
    ranks: [],
    strengths: [],
    weaknesses: [],
    lateGoalsFor: 0,
    lateGoalsAgainst: 0,
    timelines: 0,
    dangers: [],
    suggestions: [],
    ...over,
  });

  const openOpponent = async (answer: OpponentReport) => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    vi.mocked(getOpponentReport).mockResolvedValue(answer);
    render(<AnalysisTab gameState={game} onNavigate={vi.fn()} />);
    fireEvent.click(screen.getByRole("tab", { name: "analysis.section.opponent" }));
    await screen.findByText(/analysis\.opponent\.setup/);
  };

  /** Given a final at a neutral ground, then the report says so. */
  it("says a match is at a neutral ground", async () => {
    await openOpponent(
      report({
        fixture: {
          fixtureId: "f9",
          date: "2027-05-29",
          homeTeamId: "rival",
          awayTeamId: "mine",
          competitionId: "L1",
          neutral: true,
        } as OpponentReport["fixture"],
      }),
    );
    expect(screen.getByText("analysis.opponent.neutral")).toBeInTheDocument();
  });

  /** Given an opponent there is enough on, then scouting is not offered and no neutral ground is
   *  claimed. */
  it("offers no scouting when enough is recorded", async () => {
    await openOpponent(report());
    expect(
      screen.queryByRole("button", { name: "analysis.opponent.openScouting" }),
    ).not.toBeInTheDocument();
    expect(screen.queryByText("analysis.opponent.neutral")).not.toBeInTheDocument();
  });

  const openPlayers = async (rows: PlayerRow[], total = rows.length) => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    vi.mocked(getPlayerStatistics).mockResolvedValue({ ...table(rows), total });
    const onSelectPlayer = vi.fn();
    render(<AnalysisTab gameState={game} onSelectPlayer={onSelectPlayer} />);
    fireEvent.click(screen.getByRole("tab", { name: "analysis.section.players" }));
    await screen.findByRole("region", { name: "analysis.players.title" });
    return onSelectPlayer;
  };

  /** Given the players table saved, then the file holds every row of the selection. */
  it("exports the players table", async () => {
    vi.mocked(saveExport).mockResolvedValue(true);
    await openPlayers([row()]);
    fireEvent.click(screen.getByRole("button", { name: "export.saveCsv" }));
    await screen.findByText("export.saved");
    expect(vi.mocked(saveExport).mock.calls[0][1]).toContain("Kane");
  });

  /** Given two players ticked and compared, when a name is pressed there, then that profile is
   *  asked for. */
  it("leads from the players comparison to a profile", async () => {
    vi.mocked(comparePlayers).mockResolvedValue(
      [row(), row({ playerId: "p2", name: "Musiala" })].map(
        (r) =>
          ({
            playerId: r.playerId,
            name: r.name,
            retired: false,
            age: 30,
            position: "Striker",
            alternatePositions: [],
            teamId: "mine",
            familiarity: "own",
            rating: null,
            report: null,
            attributes: null,
            assessedCeiling: null,
            marketValue: null,
            weeklyWage: null,
            contractEnd: null,
            injured: false,
            season: null,
            readings: [],
          }) as ComparedPlayer,
      ),
    );
    const onSelectPlayer = await openPlayers([row(), row({ playerId: "p2", name: "Musiala" })]);
    for (const player of ["Kane", "Musiala"]) {
      fireEvent.click(
        screen.getByRole("checkbox", {
          name: `scouting.dossier.selectToCompare|player=${player}`,
        }),
      );
    }
    fireEvent.click(screen.getByRole("button", { name: "scouting.dossier.compare|count=2" }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.click(await within(dialog).findByRole("button", { name: "Musiala" }));
    expect(onSelectPlayer).toHaveBeenCalledWith("p2");
  });

  /** Given the last page of players, then Next stays focusable and asks for nothing further. */
  it("keeps the paging button where the focus is on the last page", async () => {
    await openPlayers([row()]);
    const next = screen.getByRole("button", { name: "analysis.players.next" });
    expect(next).toHaveAttribute("aria-disabled", "true");
    expect(next).toBeEnabled();
    const asked = vi.mocked(getPlayerStatistics).mock.calls.length;
    next.focus();
    fireEvent.click(next);
    expect(next).toHaveFocus();
    expect(vi.mocked(getPlayerStatistics).mock.calls).toHaveLength(asked);
  });
  /** Given one player ticked, then Compare opens nothing: there is no one to set beside him. */
  it("opens no comparison for a single player", async () => {
    await openPlayers([row()]);
    fireEvent.click(
      screen.getByRole("checkbox", { name: "scouting.dossier.selectToCompare|player=Kane" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "scouting.dossier.compare|count=1" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  /** Given the next page still loading, then the held rows are not counted as that page, and they
   *  cannot be exported as it. */
  it("claims nothing about a page that is still loading", async () => {
    await openPlayers([row()], 40);
    const range = screen.getByText("analysis.players.range|from=1,to=1,total=40");
    vi.mocked(getPlayerStatistics).mockReturnValue(new Promise(() => {}));
    fireEvent.click(screen.getByRole("button", { name: "analysis.players.next" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "export.saveCsv" })).toBeDisabled(),
    );
    expect(range).toHaveTextContent("analysis.players.range|from=1,to=1,total=40");
  });

  /** Given another season picked and its figures still loading, then the picker shows the choice,
   *  not the season of the figures still on screen. */
  it("shows the chosen season while its figures load", async () => {
    vi.mocked(getTeamAnalysis).mockResolvedValue(analysis());
    render(<AnalysisTab gameState={game} />);
    await screen.findByText("analysis.results.title");
    vi.mocked(getTeamAnalysis).mockReturnValue(new Promise(() => {}));
    const picker = screen.getByRole("combobox", { name: "analysis.season.label" });
    fireEvent.click(picker);
    fireEvent.click(await screen.findByRole("option", { name: "2025" }));
    expect(picker).toHaveTextContent("2025");
  });
});
