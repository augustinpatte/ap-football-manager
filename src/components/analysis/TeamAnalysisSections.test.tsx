import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { Detail, Summary, TeamAnalysis } from "../../services/teamAnalysisService";
import { type AnalysisContext, DetailCard } from "./TeamAnalysisSections";

const t = (key: string, options?: Record<string, string | number>) =>
  options ? `${key} ${Object.values(options).join(" ")}` : key;

const detail = (overrides: Partial<Detail> = {}): Detail => ({
  measuredMatches: 2,
  shots: 20,
  shotsOnTarget: 8,
  goalsInMeasured: 3,
  passesCompleted: 224,
  passesAttempted: 353,
  tacklesWon: 24,
  tackleMatches: 1,
  interceptions: 10,
  shotsPerMatch: 10,
  goalsPerMeasuredMatch: 1.5,
  tacklesPerMatch: 24,
  interceptionsPerMatch: 5,
  conversion: 0.15,
  accuracy: 0.4,
  possession: 50,
  passAccuracy: null,
  passSplit: [],
  ...overrides,
});

const render_ = (d: Detail) => {
  const summary = { played: 2, detail: d } as unknown as Summary;
  const ctx: AnalysisContext = {
    analysis: {} as TeamAnalysis,
    t,
    names: { club: (id) => id, competition: (id) => id ?? "", date: (date) => date },
    onOpenMatch: () => {},
  };
  render(<DetailCard ctx={ctx} summary={summary} />);
};

describe("DetailCard pass definitions", () => {
  /**
   * Given a club whose measured matches include a classic match (a chain-of-play log) and a managed
   *       one (every pass),
   * Then the card gives no pooled completion rate and lists each definition on its own line.
   */
  it("lists each pass definition on its own and pools nothing", () => {
    render_(
      detail({
        passSplit: [
          { family: "chain", matches: 1, completed: 24, attempted: 26, perMatch: 26, accuracy: 92 },
          {
            family: "spatial",
            matches: 1,
            completed: 200,
            attempted: 327,
            perMatch: 327,
            accuracy: 61,
          },
        ],
      }),
    );

    expect(
      screen.getByText(/^analysis\.detail\.passSplit\.chain 1 26(\.0)? 92/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/^analysis\.detail\.passSplit\.spatial 1 327(\.0)? 61/),
    ).toBeInTheDocument();
    expect(screen.getAllByText("analysis.notMeasured").length).toBeGreaterThan(0);
  });

  it("shows a single completion rate where one definition was counted", () => {
    render_(
      detail({
        passAccuracy: 92,
        passSplit: [
          { family: "chain", matches: 2, completed: 48, attempted: 52, perMatch: 26, accuracy: 92 },
        ],
      }),
    );

    expect(screen.queryByText(/analysis\.detail\.passSplit\./)).not.toBeInTheDocument();
    expect(screen.getByText("92%")).toBeInTheDocument();
  });
});
