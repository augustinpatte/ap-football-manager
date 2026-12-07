import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import TeamProfileHistoryCard from "./TeamProfileHistoryCard";
import type { TeamProfileTranslate } from "./TeamProfile.types";
import { derivePastChampions } from "../hallOfFame/HallOfFameWorldTab.model";
import type { GameStateData, TeamData, TeamSeasonRecord } from "../../store/gameStore";

vi.mock("./TeamSeasonHistoryChart", () => ({
  TeamSeasonHistoryChart: ({ history }: { history: unknown[] }) => (
    <div data-testid="chart">{history.length}</div>
  ),
}));

const season = (
  year: number,
  origin: TeamSeasonRecord["origin"],
  position = 1,
): TeamSeasonRecord => ({
  season: year,
  origin,
  league_position: position,
  played: 38,
  won: 20,
  drawn: 8,
  lost: 10,
  goals_for: 60,
  goals_against: 40,
});

const t = ((key: string) => key) as unknown as TeamProfileTranslate;

describe("TeamProfileHistoryCard provenance", () => {
  /**
   * Given a real club with two seasons the generator made up and one it played
   * When its profile history renders
   * Then only the played season is a row (and in the chart), and a note says earlier seasons are
   *      not recorded.
   */
  it("shows the played season and says earlier ones are not recorded", () => {
    render(
      <TeamProfileHistoryCard
        history={[
          season(2023, "Invented", 2),
          season(2024, "Invented", 1),
          season(2026, "Recorded", 6),
        ]}
        t={t}
      />,
    );
    expect(screen.getByText("2026/2027")).toBeInTheDocument();
    expect(screen.queryByText("2024/2025")).toBeNull();
    expect(screen.getByTestId("chart")).toHaveTextContent("1");
    expect(screen.getByText("teamProfile.earlierSeasonsNotRecorded")).toBeInTheDocument();
  });

  /**
   * Given a real club whose whole history was made up
   * When its profile history renders
   * Then the card does not vanish silently: it says the seasons are not recorded.
   */
  it("explains an empty history rather than hiding the card", () => {
    render(<TeamProfileHistoryCard history={[season(2024, "Invented")]} t={t} />);
    expect(screen.getByText("teamProfile.earlierSeasonsNotRecorded")).toBeInTheDocument();
    expect(screen.queryByTestId("chart")).toBeNull();
  });

  /**
   * Given a fictional world's generated past
   * When its profile history renders
   * Then it is shown as before, with no note.
   */
  it("shows a fictional world's generated past without a note", () => {
    render(<TeamProfileHistoryCard history={[season(2024, "Generated")]} t={t} />);
    expect(screen.getByText("2024/2025")).toBeInTheDocument();
    expect(screen.queryByText("teamProfile.earlierSeasonsNotRecorded")).toBeNull();
  });
});

describe("derivePastChampions provenance", () => {
  /**
   * Given a real club that "won the league" only in a made-up season and in a played one
   * When the past champions are listed
   * Then only the played title is listed.
   */
  it("lists played titles only", () => {
    const team = {
      id: "fm-c-1",
      name: "Real FC",
      history: [season(2022, "Invented"), season(2026, "Recorded")],
    } as unknown as TeamData;
    const champions = derivePastChampions({ teams: [team] } as unknown as GameStateData);
    expect(champions.map((entry) => entry.season)).toEqual([2026]);
  });
});
