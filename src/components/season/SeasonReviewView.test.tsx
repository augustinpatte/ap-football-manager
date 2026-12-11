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
  topScorer: { playerId: "p1", name: "Ada", value: 24, appearances: 30 },
  assistLeader: null,
  bestRated: { playerId: "p2", name: "Bo", value: 7.456, appearances: 28 },
  academyBreakthrough: null,
  mostImproved: null,
  largestWin: null,
  milestones: [],
  transfers: null,
  squad: { arrived: 4, left: 3, promotedFromAcademy: 1 },
  previous: null,
  unavailable: [],
  sealed: true,
};

const view = (review: SeasonReview) =>
  render(
    <SeasonReviewView
      review={review}
      clubName={(id) => (id === "c9" ? "Lincoln" : "Bayern")}
      competitionName={(_id, fallback) => fallback}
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
          },
          {
            playerId: "b",
            name: "Borrowed",
            date: "2026-09-02",
            otherClubId: "c9",
            // A loan that carries a fee in the data: it must still stay out of the money shown.
            fee: 1_000_000,
            loan: true,
          },
        ],
        departures: [],
        netFeesReceived: -4_000_000,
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
});
