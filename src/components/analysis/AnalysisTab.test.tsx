import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  type Detail,
  getTeamAnalysis,
  type Summary,
  type TeamAnalysis,
} from "../../services/teamAnalysisService";
import type { GameStateData } from "../../store/gameStore";
import AnalysisTab from "./AnalysisTab";

vi.mock("../../services/teamAnalysisService", () => ({ getTeamAnalysis: vi.fn() }));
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
  clock: { current_date: "2026-09-10" },
} as unknown as GameStateData;

const detail = (measured: number): Detail => ({
  measuredMatches: measured,
  shots: measured * 12,
  shotsOnTarget: measured * 5,
  goalsInMeasured: measured,
  passesCompleted: measured * 400,
  passesAttempted: measured * 500,
  tacklesWon: 0,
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
  matches: [
    {
      fixtureId: "f2",
      season: 2026,
      date: "2026-09-08",
      competition: "League",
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
    expect(screen.getByText("analysis.standing.cohort|min=5")).toBeInTheDocument();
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
});
