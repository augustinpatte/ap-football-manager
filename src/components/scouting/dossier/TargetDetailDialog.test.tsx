import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { ScoutingTargetView } from "../../../services/scoutingService";
import TargetDetailDialog from "./TargetDetailDialog";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, unknown>) =>
      params ? `${key}:${JSON.stringify(params)}` : key,
    i18n: { language: "en" },
  }),
}));

function target(report: Partial<NonNullable<ScoutingTargetView["report"]>>): ScoutingTargetView {
  return {
    player_id: "p1",
    full_name: "Ada Prospect",
    age: 19,
    natural_position: "Striker",
    alternate_positions: [],
    nationality: "GB",
    team_id: "club-2",
    team_name: "Rival FC",
    rating: {
      kind: "estimate",
      low: 58,
      high: 66,
      confidence: "moderate",
      current: true,
      scouted_on: "2026-08-01",
    },
    market_value: 1,
    weekly_wage: 1,
    contract_end: "2027-06-30",
    is_free_agent: false,
    transfer_listed: false,
    loan_listed: false,
    injured: false,
    status: "current",
    shortlisted: false,
    being_scouted: false,
    outlook: "high_growth",
    squad_impact: "cover",
    fee_affordable: true,
    wage_permitted: true,
    risks: [],
    report: {
      scouted_on: "2026-08-01",
      scout_name: "Sam Scout",
      reports: 1,
      ability: { low: 58, high: 66 },
      potential: { low: 70, high: 84 },
      confidence: "moderate",
      strengths: [],
      weaknesses: [],
      ...report,
    },
  } as unknown as ScoutingTargetView;
}

const render_ = (view: ScoutingTargetView) =>
  render(
    <TargetDetailDialog
      target={view}
      canScout
      onClose={vi.fn()}
      onToggleShortlist={vi.fn()}
      onScoutAgain={vi.fn()}
    />,
  );

describe("TargetDetailDialog", () => {
  /** Given a report, then the screen calls it an estimate and says it can be wrong, not that it holds the truth. */
  it("calls the range an estimate that can miss", () => {
    render_(target({}));
    expect(screen.getByText(/scouting\.dossier\.estimateNote/)).toBeInTheDocument();
    expect(screen.queryByText("scouting.dossier.readingsDisagree")).not.toBeInTheDocument();
    expect(screen.queryByText("scouting.dossier.legacyReport")).not.toBeInTheDocument();
  });

  /** Given scouts who disagree, then the dialog says the range is wider for it. */
  it("says when the scouts disagree", () => {
    render_(target({ readings_disagree: true, reports: 2 }));
    expect(screen.getByText("scouting.dossier.readingsDisagree")).toBeInTheDocument();
  });

  /** Given a report from before estimates could miss, then it is labelled as an older one. */
  it("labels a legacy report", () => {
    render_(target({ legacy: true }));
    expect(screen.getByText("scouting.dossier.legacyReport")).toBeInTheDocument();
  });

  /** Given scouts who agree on his ability but disagree on his potential, then the dialog says so for
   *  the potential only; it does not claim the ability is contested, and the potential is not shown as consensus. */
  it("says when only the potential is contested", () => {
    render_(target({ potential_readings_disagree: true, reports: 2 }));
    expect(screen.getByText("scouting.dossier.potentialReadingsDisagree")).toBeInTheDocument();
    expect(screen.queryByText("scouting.dossier.readingsDisagree")).not.toBeInTheDocument();
  });

  /** Given a range written by an earlier rule, then the dialog says agreement on it is not known and
   *  claims neither a disagreement nor, by silence, a consensus. */
  it("says when agreement on an older range is not known", () => {
    render_(target({ disagreement_not_assessed: true, reports: 2 }));
    expect(screen.getByText("scouting.dossier.disagreementNotAssessed")).toBeInTheDocument();
    expect(screen.queryByText("scouting.dossier.readingsDisagree")).not.toBeInTheDocument();
    expect(
      screen.queryByText("scouting.dossier.potentialReadingsDisagree"),
    ).not.toBeInTheDocument();
  });
});
