import { render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import i18n from "../../i18n";
import PostMatchScreen from "./PostMatchScreen";
import { makeGameState, makeSnapshot } from "./matchScreenFixtures";
import { tieVerdictOf } from "./tieVerdict";
import type { LeagueData } from "../../store/types";
import { ThemeProvider } from "../../context/ThemeContext";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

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

// Alpha FC ("team1", seeded: hosts the return leg) against Beta FC ("team2", hosts the first leg).
function competitionWith(
  resolution: NonNullable<LeagueData["league_phase"]>["ties"][number]["resolution"],
  stage: "SemiFinals" | "Final" = "SemiFinals",
): LeagueData {
  return {
    id: "cl",
    rules: { format: "LeaguePhaseAndKnockout" },
    league_phase: {
      ties: [
        {
          id: "tie-1",
          stage,
          slot: 0,
          path: 1,
          seeded_team_id: "team1",
          unseeded_team_id: "team2",
          fixture_ids: stage === "Final" ? ["return"] : ["first", "return"],
          resolution,
        },
      ],
    },
  } as unknown as LeagueData;
}

function renderLeg(
  homeGoals: number,
  awayGoals: number,
  competition: LeagueData,
  reopened: boolean,
  shootout: [number, number] | null = null,
) {
  const snapshot = { ...makeSnapshot(), home_score: homeGoals, away_score: awayGoals };
  const gameState = { ...makeGameState(), competitions: [competition] };
  return render(
    <ThemeProvider>
      <PostMatchScreen
        snapshot={snapshot}
        gameState={gameState as never}
        userSide="Home"
        isSpectator={false}
        importantEvents={[]}
        storedResult={
          reopened
            ? ({
                home_goals: homeGoals,
                away_goals: awayGoals,
                home_scorers: [],
                away_scorers: [],
                home_penalties: shootout?.[0] ?? null,
                away_penalties: shootout?.[1] ?? null,
              } as never)
            : null
        }
        fixtureRef={{ competitionId: "cl", fixtureId: "return" }}
        onContinue={vi.fn()}
        onFinish={vi.fn()}
      />
    </ThemeProvider>,
  );
}

afterEach(async () => {
  await i18n.changeLanguage("en");
});

describe("a tie's verdict on the post-match page", () => {
  // The return leg Alpha won 2-0 after Beta's 2-0 first leg: level on aggregate, Beta win the shootout.
  const wonTheLegLostTheTie = competitionWith({
    winner_id: "team2",
    seeded_goals: 2,
    unseeded_goals: 2,
    penalties: [3, 4],
    decision: "Penalties",
  });
  // The return leg Alpha lost 0-2 after winning the first leg 2-0 away: level, Alpha win the shootout.
  const lostTheLegWonTheTie = competitionWith({
    winner_id: "team1",
    seeded_goals: 2,
    unseeded_goals: 2,
    penalties: [4, 3],
    decision: "Penalties",
  });

  it.each([
    ["live", false],
    ["reopened", true],
  ])(
    "Given a 2-0 win at home that ends on penalties against, When the %s report is shown, Then the leg is a victory and the tie is lost",
    (_label, reopened) => {
      renderLeg(2, 0, wonTheLegLostTheTie, reopened, [3, 4]);
      expect(screen.getByText("Victory")).toBeInTheDocument();
      const verdict = screen.getByRole("region", { name: "Tie result" });
      expect(within(verdict).getByText("Eliminated from the tie")).toBeInTheDocument();
      expect(within(verdict).getByText("Aggregate: Alpha FC 2–2 Beta FC")).toBeInTheDocument();
      expect(within(verdict).getByText("Beta FC win 4–3 on penalties")).toBeInTheDocument();
    },
  );

  it.each([
    ["live", false],
    ["reopened", true],
  ])(
    "Given a 0-2 defeat at home that ends on penalties for, When the %s report is shown, Then the leg is a defeat and the tie is won",
    (_label, reopened) => {
      renderLeg(0, 2, lostTheLegWonTheTie, reopened, [4, 3]);
      expect(screen.getByText("Defeat")).toBeInTheDocument();
      const verdict = screen.getByRole("region", { name: "Tie result" });
      expect(within(verdict).getByText("Qualified for the next round")).toBeInTheDocument();
      expect(within(verdict).getByText("Aggregate: Alpha FC 2–2 Beta FC")).toBeInTheDocument();
      expect(within(verdict).getByText("Alpha FC win 4–3 on penalties")).toBeInTheDocument();
    },
  );

  it.each([
    ["live", false],
    ["reopened", true],
  ])(
    "Given a drawn return leg decided on penalties, When the %s report is shown, Then the leg is a draw, not a win for the shootout winner",
    (_label, reopened) => {
      // The stored result carries the shootout (3-4 against), as a reopened report does.
      renderLeg(1, 1, wonTheLegLostTheTie, reopened, [3, 4]);
      expect(screen.getByText("Draw")).toBeInTheDocument();
      expect(screen.queryByText("Victory")).not.toBeInTheDocument();
      expect(screen.queryByText("Defeat")).not.toBeInTheDocument();
    },
  );

  it("Given a single-leg final decided on penalties, Then the shootout does decide the match's result (positive control)", () => {
    const final = competitionWith(
      {
        winner_id: "team1",
        seeded_goals: 1,
        unseeded_goals: 1,
        penalties: [5, 4],
        decision: "Penalties",
      },
      "Final",
    );
    renderLeg(1, 1, final, true, [5, 4]);
    expect(screen.getByText("Victory")).toBeInTheDocument();
  });

  it("Given a decided tie with an uneven aggregate, Then the aggregate is shown in this match's home/away order", () => {
    const decided = competitionWith({
      winner_id: "team1",
      seeded_goals: 3,
      unseeded_goals: 1,
      penalties: null,
      decision: "Aggregate",
    });
    // Alpha (seeded, home in the return leg) scored 3 over the tie, Beta 1.
    renderLeg(2, 0, decided, false);
    expect(screen.getByText("Aggregate: Alpha FC 3–1 Beta FC")).toBeInTheDocument();
  });

  it("Given the verdict is read in French, Then every part of it is translated", async () => {
    await i18n.changeLanguage("fr");
    renderLeg(2, 0, wonTheLegLostTheTie, false);
    const verdict = screen.getByRole("region", { name: "Résultat de la confrontation" });
    expect(within(verdict).getByText("Éliminé de la confrontation")).toBeInTheDocument();
    expect(within(verdict).getByText("Beta FC s'impose 4–3 aux tirs au but")).toBeInTheDocument();
  });

  it("Given a tie with no resolution yet, Then no verdict is claimed", () => {
    renderLeg(2, 0, competitionWith(null), false);
    expect(screen.queryByRole("region", { name: "Tie result" })).not.toBeInTheDocument();
  });

  it("Given a single-leg final, Then the winner is named without an aggregate", () => {
    const final = competitionWith(
      {
        winner_id: "team1",
        seeded_goals: 1,
        unseeded_goals: 1,
        penalties: [5, 4],
        decision: "Penalties",
      },
      "Final",
    );
    renderLeg(1, 1, final, false);
    const verdict = screen.getByRole("region", { name: "Tie result" });
    expect(within(verdict).getByText("Alpha FC win the final")).toBeInTheDocument();
    expect(within(verdict).queryByText(/Aggregate/)).not.toBeInTheDocument();
  });
});

describe("tieVerdictOf", () => {
  it("finds a tie in a later competition when the reference names none", () => {
    const resolved = competitionWith({
      winner_id: "team1",
      seeded_goals: 1,
      unseeded_goals: 0,
      penalties: null,
      decision: "Aggregate",
    });
    const unrelated = { id: "other", league_phase: { ties: [] } } as unknown as LeagueData;
    expect(tieVerdictOf([unrelated, resolved], { fixtureId: "return" }, "team1")?.winnerId).toBe(
      "team1",
    );
  });

  it("orients the aggregate and the shootout to the match's home side", () => {
    const competition = competitionWith({
      winner_id: "team2",
      seeded_goals: 3,
      unseeded_goals: 3,
      penalties: [2, 4],
      decision: "Penalties",
    });
    const forReturnLeg = tieVerdictOf([competition], { fixtureId: "return" }, "team1");
    expect(forReturnLeg).toMatchObject({
      winnerId: "team2",
      homeAggregate: 3,
      awayAggregate: 3,
      penalties: { won: 4, lost: 2 },
    });
    // The first leg's page: its home side is the UNSEEDED club, so the aggregate reads the other way.
    const uneven = competitionWith({
      winner_id: "team1",
      seeded_goals: 3,
      unseeded_goals: 1,
      penalties: null,
      decision: "Aggregate",
    });
    expect(tieVerdictOf([uneven], { fixtureId: "first" }, "team2")).toMatchObject({
      homeAggregate: 1,
      awayAggregate: 3,
    });
    expect(tieVerdictOf([competition], { fixtureId: "unknown" }, "team1")).toBeNull();
  });
});
