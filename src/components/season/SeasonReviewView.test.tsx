import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { SeasonReview } from "../../services/seasonReviewService";
import SeasonReviewView from "./SeasonReviewView";

const t = (key: string, options?: Record<string, string | number>) =>
  options && Object.keys(options).length > 0
    ? `${key}|${Object.entries(options)
        .map(([k, v]) => `${k}=${v}`)
        .join(",")}`
    : key;

const base: SeasonReview = {
  season: 2026,
  clubId: "c1",
  clubName: "Bayern",
  managerId: "m",
  managerName: "A B",
  managerFrom: null,
  partialTenure: false,
  startedOn: "2026-08-01",
  endedOn: "2027-05-24",
  league: {
    competitionId: "bl",
    name: "Bundesliga",
    position: 2,
    teams: 18,
    points: 70,
    won: 21,
    drawn: 7,
    lost: 6,
    goalsFor: 80,
    goalsAgainst: 35,
    championId: "c2",
    championName: "Dortmund",
  },
  divisionMove: "stayed",
  nextDivisionId: "bl",
  nextDivisionName: "Bundesliga",
  competitions: [],
  objectives: [{ objectiveType: "LeaguePosition", target: 3, met: true }],
  leaderScope: "clubCompetitive",
  leaderMatches: 41,
  leaderFrom: "2026-08-15",
  topScorer: { playerId: "p1", name: "Ada", value: 24, appearances: 30 },
  assistLeader: null,
  bestRated: { playerId: "p2", name: "Bo", value: 7.456, appearances: 28 },
  academyBreakthrough: null,
  mostImproved: null,
  largestWin: null,
  milestones: [],
  transfers: null,
  finances: null,
  squad: { arrived: 4, left: 3, promotedFromAcademy: 1 },
  previous: null,
  unavailable: [],
  sealed: true,
  compacted: [],
};

const view = (review: SeasonReview) =>
  render(
    <SeasonReviewView
      review={review}
      clubName={(id) => (id === "c9" ? "Lincoln" : "Bayern")}
      competitionName={(_id, fallback) => fallback}
      roundName={(name) => `R(${name})`}
      formatDate={(d) => `D(${d})`}
      formatMoney={(n) => `M${n}`}
      t={t}
    />,
  );

describe("SeasonReviewView", () => {
  /** Given a season's table, then the line says the position, points, record and goals in one sentence. */
  it("states the league line and the board objectives", () => {
    view(base);
    expect(
      screen.getByText(
        /seasonReview\.league\|position=2,teams=18,league=Bundesliga,points=70,won=21,drawn=7,lost=6,gf=80,ga=35/,
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/boardObjectives\.objective\.LeaguePosition\|target=3/),
    ).toBeInTheDocument();
    expect(screen.getByText("seasonReview.objectiveMet")).toBeInTheDocument();
  });

  /** Given a manager who joined mid-season, then the review says the table is the club's and his record starts then. */
  it("scopes a part-season tenure", () => {
    view({ ...base, partialTenure: true, managerFrom: "2027-01-10" });
    expect(screen.getByRole("note")).toHaveTextContent(
      "seasonReview.partialTenure|date=D(2027-01-10)",
    );
  });

  /** Given parts the game could not establish, then they are named, and no invented person is shown. */
  it("names what could not be established and invents nothing", () => {
    view({
      ...base,
      unavailable: ["academyBreakthrough", "mostImproved"],
      bestRated: null,
      topScorer: null,
    });
    expect(screen.getByRole("note")).toHaveTextContent("seasonReview.part.academyBreakthrough");
    expect(screen.queryByText(/seasonReview\.breakthrough/)).not.toBeInTheDocument();
    expect(screen.queryByText(/seasonReview\.topScorer/)).not.toBeInTheDocument();
  });

  /** Given moves, then a loan has no fee shown, a permanent move does, and the net is named as received or paid. */
  it("lists the moves with their fees and keeps loans out of the money", () => {
    view({
      ...base,
      transfers: {
        arrivals: [
          {
            playerId: "a",
            name: "In",
            date: "2026-09-01",
            otherClubId: "c9",
            fee: 4_000_000,
            loan: false,
            conversion: false,
            retired: false,
          },
          {
            playerId: "b",
            name: "Borrowed",
            date: "2026-09-02",
            otherClubId: "c9",
            // A loan that carries a fee in the data: it must still stay out of the money shown.
            fee: 1_000_000,
            loan: true,
            conversion: false,
            retired: false,
          },
        ],
        departures: [],
        netFeesReceived: -4_000_000,
        netLoanFeesReceived: 0,
        permanentMovesWithoutFee: 0,
      },
    });
    expect(
      screen.getByText(/seasonReview\.arrivalLine\|name=In,club=Lincoln.*M4000000/),
    ).toBeInTheDocument();
    const loan = screen.getByText(/seasonReview\.arrivalLine\|name=Borrowed/);
    expect(loan).toHaveTextContent("seasonReview.onLoan");
    expect(loan).not.toHaveTextContent("M1000000");
    expect(screen.getByText(/seasonReview\.netPaid\|amount=M4000000/)).toBeInTheDocument();
    expect(screen.getByText("seasonReview.transfersNote")).toBeInTheDocument();
  });

  /** Given milestones of a player and of the club, then each is worded with the key of its kind. */
  it("words a player's and a club's milestones", () => {
    view({
      ...base,
      milestones: [
        {
          key: "k1",
          kind: "clubTitle",
          subject: "club",
          subjectId: "c1",
          subjectName: "Bayern",
          date: "2027-05-20",
          competitionId: "bl",
          value: 0,
          detail: "",
        },
        {
          key: "k2",
          kind: "firstGoal",
          subject: "player",
          subjectId: "p1",
          subjectName: "Ada",
          date: "2026-09-12",
          competitionId: "",
          value: 1,
          detail: "",
        },
      ],
    });
    expect(screen.getByText(/seasonReview\.milestone\.clubTitle/)).toBeInTheDocument();
    expect(screen.getByText(/playerProfile\.timeline\.kind\.firstGoal/)).toBeInTheDocument();
  });

  /** Given an unsealed review (the renewal is not known), then no division move is claimed. */
  it("claims no division move before the renewal is known", () => {
    view({ ...base, sealed: false, divisionMove: "promoted" });
    expect(screen.queryByText(/seasonReview\.move/)).not.toBeInTheDocument();
  });

  /** Given a sealed review of a promotion, then the move is claimed (the control for the case above). */
  it("states the division move once the renewal is known", () => {
    view({ ...base, sealed: true, divisionMove: "promoted" });
    expect(screen.getByText(/seasonReview\.move\.promoted/)).toBeInTheDocument();
  });

  /** Given a purchase after a loan, a retired departure and a move with no fee recorded, then each is
   *  worded as what it is, and a missing fee is never shown as a price of nothing. */
  it("words a conversion, a retirement and a missing fee as themselves", () => {
    const move = { date: "2026-09-01", otherClubId: "c9", loan: false };
    view({
      ...base,
      transfers: {
        arrivals: [
          {
            ...move,
            playerId: "a",
            name: "Bought",
            fee: 1_000_000,
            conversion: true,
            retired: false,
          },
          { ...move, playerId: "b", name: "NoFee", fee: null, conversion: false, retired: false },
        ],
        departures: [
          { ...move, playerId: "c", name: "Gone", fee: 500_000, conversion: false, retired: true },
        ],
        netFeesReceived: -500_000,
        netLoanFeesReceived: -250_000,
        permanentMovesWithoutFee: 1,
      },
    });
    expect(screen.getByText(/name=Bought/)).toHaveTextContent("seasonReview.boughtAfterLoan");
    expect(screen.getByText(/name=Gone/)).toHaveTextContent("seasonReview.sinceRetired");
    expect(screen.getByText(/name=NoFee/).textContent).not.toMatch(/M0|M\d/);
    expect(screen.getByText(/seasonReview\.loanFeesPaid\|amount=M250000/)).toBeInTheDocument();
    expect(screen.getByText(/seasonReview\.feesMissing\|count=1/)).toBeInTheDocument();
  });

  /** Given the season's money, then income, expenses, wages, net movement and closing cash are shown as
   *  the backend gave them, with transfer fees apart; a review without finances shows no section. */
  it("shows the season's money, and nothing when the journal could not establish it", () => {
    const finances = {
      income: 91_000_000,
      expenses: 83_500_000,
      netCashMovement: -2_250_000,
      closingCash: 12_340_000,
      openingCash: 14_590_000,
      playerWages: 61_000_000,
      staffWages: 4_100_000,
      transferFeesPaid: 9_750_000,
      transferFeesReceived: 0,
      lines: [{ kind: "transfer_fee_out", amount: -9_750_000 }],
    };
    const { unmount } = view({ ...base, finances });
    expect(
      screen.getByText(/seasonReview\.finances\.income\|amount=M91000000/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/seasonReview\.finances\.netDown\|amount=M2250000/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/seasonReview\.finances\.closing\|amount=M12340000/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/seasonReview\.finances\.fees\|paid=M9750000,received=M0/),
    ).toBeInTheDocument();
    unmount();
    view({ ...base, finances: null, unavailable: ["finances"] });
    expect(screen.queryByText(/seasonReview\.finances\.income/)).not.toBeInTheDocument();
    expect(screen.getByRole("note")).toHaveTextContent("seasonReview.part.finances");
  });

  /** Given leaders counted club by club, then the review says over how many matches and from when;
   *  given a review from before that, then it says the figures are season totals. */
  it("says what the leaders count", () => {
    const { unmount } = view(base);
    expect(
      screen.getByText("seasonReview.leadersScope|matches=41,date=D(2026-08-15)"),
    ).toBeInTheDocument();
    unmount();
    view({ ...base, leaderScope: "seasonCounters", leaderMatches: 0, leaderFrom: null });
    expect(screen.getByText("seasonReview.leadersLegacy")).toBeInTheDocument();
  });

  /** Given cups the club won, lost in the final, reached a round of, and an edition without rounds,
   *  then each reads as what the record knows and no more. */
  it("distinguishes a winner, a finalist, a round reached and an unknown stage", () => {
    const cup = (id: string, extra: object) => ({
      competitionId: id,
      name: id,
      championId: "c2",
      championName: "Dortmund",
      won: false,
      furthestRoundId: "",
      furthestRoundName: "",
      runnerUp: false,
      ...extra,
    });
    view({
      ...base,
      competitions: [
        cup("won", { won: true, championId: "c1" }),
        cup("final", { runnerUp: true, furthestRoundId: "f", furthestRoundName: "Final" }),
        cup("semi", { furthestRoundId: "s", furthestRoundName: "Semifinal" }),
        cup("unknown", {}),
      ],
    });
    expect(screen.getByText(/seasonReview\.competitionWon\|competition=won/)).toBeInTheDocument();
    expect(
      screen.getByText(/seasonReview\.competitionRunnerUp\|competition=final/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/seasonReview\.competitionReached\|competition=semi,round=R\(Semifinal\)/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/seasonReview\.competitionLost\|competition=unknown/),
    ).toBeInTheDocument();
  });

  /** Given an old review whose detail was compacted, then the page names what went, and the totals stay. */
  it("names the detail a long career's old review no longer carries", () => {
    view({
      ...base,
      compacted: ["transferLines", "milestones"],
      transfers: {
        arrivals: [],
        departures: [],
        netFeesReceived: 2_000_000,
        netLoanFeesReceived: 0,
        permanentMovesWithoutFee: 0,
      },
    });
    expect(
      screen.getByText(
        /seasonReview\.compacted\|parts=seasonReview\.part\.transferLines, seasonReview\.part\.milestones/,
      ),
    ).toBeInTheDocument();
    expect(screen.getByText(/seasonReview\.netReceived\|amount=M2000000/)).toBeInTheDocument();
  });
});
