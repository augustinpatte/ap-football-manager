import { describe, expect, it } from "vitest";

import { toCsv } from "../../lib/exports/toCsv";
import type { SeasonReview } from "../../services/seasonReviewService";
import { seasonReviewExport } from "./seasonReviewExport";
import type { ReviewContext } from "./SeasonReviewSections";

const t = (key: string, options?: Record<string, string | number>) =>
  options && Object.keys(options).length > 0
    ? `${key}|${Object.entries(options)
        .map(([k, v]) => `${k}=${v}`)
        .join(",")}`
    : key;

const move = (name: string) => ({
  playerId: name,
  name,
  date: "2026-08-02",
  otherClubId: "c2",
  fee: null,
  loan: false,
  conversion: false,
  retired: false,
});

const review = {
  season: 2026,
  clubName: "Bayern",
  managerFrom: null,
  partialTenure: false,
  startedOn: "2026-08-01",
  endedOn: "2027-05-24",
  league: null,
  competitions: [],
  objectives: [],
  leaderScope: "clubCompetitive",
  topScorer: { playerId: "p1", name: "=Ada", value: 24, appearances: 30 },
  assistLeader: null,
  bestRated: null,
  academyBreakthrough: null,
  mostImproved: null,
  largestWin: null,
  milestones: [],
  transfers: {
    arrivals: ["a", "b", "c", "d", "e", "f"].map(move),
    departures: [],
    netFeesReceived: 0,
    netLoanFeesReceived: 0,
    permanentMovesWithoutFee: 6,
  },
  finances: {
    income: 100,
    expenses: 40,
    netCashMovement: 60,
    closingCash: 160,
    openingCash: 100,
    playerWages: 30,
    staffWages: 10,
    transferFeesPaid: 0,
    transferFeesReceived: 0,
    lines: [],
  },
  squad: { arrived: 6, left: 0, promotedFromAcademy: 0 },
  unavailable: ["mostImproved"],
} as unknown as SeasonReview;

const context: ReviewContext = {
  review,
  clubName: () => "Lincoln",
  competitionName: (_id, fallback) => fallback,
  roundName: (name) => name,
  formatDate: (date) => date,
  formatMoney: (amount) => `€${amount}`,
  t,
};

describe("seasonReviewExport", () => {
  /** Given a review, then every arrival is exported (the screen shows five), the money is numbers
   *  that reconcile, what was unavailable is said, and a name cannot become a formula. */
  it("exports the whole review in the screen's words", () => {
    const document = seasonReviewExport(context);
    const csv = toCsv(document);
    expect(csv).toContain("seasonReview.arrivalLine|name=f,club=Lincoln");
    expect(csv).toContain("seasonReview.export.opening,100");
    expect(csv).toContain("seasonReview.export.movement,60");
    expect(csv).toContain("seasonReview.export.closingRow,160");
    expect(csv).toContain("seasonReview.part.mostImproved");
    expect(csv).toContain("seasonReview.topScorer|name==Ada");
    // Sections with nothing to say are left out rather than exported empty.
    expect(document.sections.map((s) => s.title)).not.toContain("seasonReview.milestones");
  });

  /** Given money whose opening nobody can establish, then that cell is blank, not zero. */
  it("leaves an unknown opening cash blank", () => {
    const unknown = {
      ...context,
      review: {
        ...review,
        finances: {
          ...(review.finances as NonNullable<SeasonReview["finances"]>),
          openingCash: null,
        },
      },
    };
    expect(toCsv(seasonReviewExport(unknown))).toContain("seasonReview.export.opening,\r\n");
  });
});
