import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  getMatchAnalysis,
  getOpponentReport,
  type MatchReview,
  type OpponentReport,
} from "../../services/analysisService";
import type { GameStateData } from "../../store/gameStore";
import MatchAnalysisButton from "./MatchAnalysisButton";
import OpponentReportButton from "./OpponentReportButton";

vi.mock("../../services/analysisService", () => ({
  getMatchAnalysis: vi.fn(),
  getOpponentReport: vi.fn(),
}));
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

const game = {
  manager: { team_id: "mine" },
  clock: { current_date: "2026-09-20" },
  teams: [{ id: "them", name: "Dortmund" }],
  competitions: [{ id: "L1", name: "Bundesliga" }],
} as unknown as GameStateData;

const side = (teamId: string, teamName: string, goals: number, measured: boolean) => ({
  teamId,
  teamName,
  goals,
  penalties: null,
  shots: measured ? 12 : null,
  shotsOnTarget: measured ? 6 : null,
  possession: null,
  passesCompleted: null,
  passesAttempted: null,
  tacklesWon: null,
  interceptions: null,
  fouls: null,
  corners: null,
  yellowCards: null,
  redCards: null,
  usualMatches: 0,
  usualShots: null,
  usualConversion: null,
});

const review: MatchReview = {
  fixtureId: "f1",
  date: "2026-09-19",
  competitionId: "L1",
  extraTime: false,
  home: side("mine", "Bayern", 1, false),
  away: side("them", "Dortmund", 3, false),
  managerHome: true,
  measured: false,
  timeline: "goalsOnly",
  moments: [
    {
      minute: 10,
      event: "Goal",
      home: false,
      playerId: "p9",
      playerName: "Guirassy",
      otherPlayerId: null,
      otherName: "",
      ownGoal: false,
    },
  ],
  marks: [],
  insights: [
    { kind: "observation", key: "notMeasured", params: {}, sample: null },
    { kind: "interpretation", key: "orderNotCause", params: {}, sample: null },
    { kind: "suggestion", key: "discipline", params: { team: "Bayern" }, sample: 6 },
  ],
};

const summary = {
  played: 1,
  wins: 1,
  draws: 0,
  losses: 0,
  goalsFor: 3,
  goalsAgainst: 1,
} as OpponentReport["season"];

const report: OpponentReport = {
  teamId: "them",
  fixture: null,
  asOf: "2026-09-20",
  form: [],
  season: summary,
  home: summary,
  away: summary,
  league: null,
  formation: "4-3-3",
  playStyle: "Balanced",
  ranks: [],
  strengths: [],
  weaknesses: [],
  lateGoalsFor: 0,
  lateGoalsAgainst: 0,
  timelines: 0,
  dangers: [],
  suggestions: [{ kind: "suggestion", key: "littleRecorded", params: { matches: "1" }, sample: 1 }],
};

describe("match-day analysis", () => {
  beforeEach(() => {
    vi.mocked(getMatchAnalysis).mockReset();
    vi.mocked(getOpponentReport).mockReset();
  });

  /** Given a stored result without measured detail, when its analysis is opened, then the score
   *  and scorers agree with the record, the statements are grouped by kind, and every unmeasured
   *  figure reads as not measured rather than zero. */
  it("shows a match with what was recorded and no more", async () => {
    vi.mocked(getMatchAnalysis).mockResolvedValue(review);
    render(<MatchAnalysisButton gameState={game} fixtureId="f1" />);
    fireEvent.click(screen.getByRole("button", { name: "analysis.match.title" }));
    const dialog = await screen.findByRole("dialog");
    expect(await within(dialog).findByText("Bayern 1–3 Dortmund")).toBeInTheDocument();
    for (const kind of ["observation", "interpretation", "suggestion"]) {
      expect(
        within(dialog).getByRole("heading", { name: `analysis.kindOf.${kind}` }),
      ).toBeInTheDocument();
    }
    expect(within(dialog).getByText(/analysis\.sample\|count=6/)).toBeInTheDocument();
    expect(within(dialog).getAllByText("analysis.notMeasured").length).toBe(22);
    expect(within(dialog).getByText("analysis.match.goalsOnly")).toBeInTheDocument();
  });

  /** Given the opponent of today's match, when the report is opened, then it is asked for that
   *  club and says how little is recorded. */
  it("asks for the report on the club about to be played", async () => {
    vi.mocked(getOpponentReport).mockResolvedValue(report);
    render(<OpponentReportButton gameState={game} teamId="them" />);
    fireEvent.click(screen.getByRole("button", { name: "analysis.opponent.title" }));
    const dialog = await screen.findByRole("dialog");
    expect(getOpponentReport).toHaveBeenCalledWith("them");
    expect(
      await within(dialog).findByText(/analysis\.opponent\.insight\.littleRecorded\|matches=1/),
    ).toBeInTheDocument();
  });
});
