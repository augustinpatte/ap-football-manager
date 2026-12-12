import type { ExportDocument, ExportSection } from "../../lib/exports/exportTable";
import { milestoneSentence } from "../../lib/milestoneSentence";
import {
  competitionLine,
  moveLine,
  PEOPLE_KEYS,
  personLine,
  type ReviewContext,
} from "./SeasonReviewSections";

/** A section of one sentence a row, in the words the screen uses. */
function said(title: string, lines: string[]): ExportSection {
  return { title, columns: [""], rows: lines.map((line) => [line]) };
}

function league(ctx: ReviewContext): ExportSection | null {
  const { review, competitionName, t } = ctx;
  const table = review.league;
  if (!table) return null;
  return said(competitionName(table.competitionId, table.name), [
    t("seasonReview.league", {
      position: table.position,
      teams: table.teams,
      league: competitionName(table.competitionId, table.name),
      points: table.points,
      won: table.won,
      drawn: table.drawn,
      lost: table.lost,
      gf: table.goalsFor,
      ga: table.goalsAgainst,
    }),
    t("seasonReview.champions", { club: table.championName }),
  ]);
}

function people(ctx: ReviewContext): ExportSection {
  const { review, clubName, formatDate, t } = ctx;
  const lines = PEOPLE_KEYS.flatMap(({ field, key }) => {
    const line = review[field];
    return line ? [personLine(field, line, t, key)] : [];
  });
  const win = review.largestWin;
  if (win) {
    lines.push(
      t("seasonReview.largestWin", {
        score: `${win.goalsFor}–${win.goalsAgainst}`,
        opponent: clubName(win.opponentId),
        date: formatDate(win.date),
      }),
    );
  }
  return said(t("seasonReview.people"), lines);
}

function transfers(ctx: ReviewContext): ExportSection[] {
  const { review, t } = ctx;
  const moves = review.transfers;
  if (!moves) return [];
  return [
    said(
      t("seasonReview.arrivals", { count: moves.arrivals.length }),
      moves.arrivals.map((m) => moveLine(ctx, m, "seasonReview.arrivalLine")),
    ),
    said(
      t("seasonReview.departures", { count: moves.departures.length }),
      moves.departures.map((m) => moveLine(ctx, m, "seasonReview.departureLine")),
    ),
  ];
}

/** The money as numbers in euros, so a spreadsheet can add them up. */
function finances(ctx: ReviewContext): ExportSection | null {
  const { review, t } = ctx;
  const money = review.finances;
  if (!money) return null;
  const rows: Array<[string, number | null]> = [
    ["opening", money.openingCash],
    ["incomeRow", money.income],
    ["expensesRow", money.expenses],
    ["playerWages", money.playerWages],
    ["staffWages", money.staffWages],
    ["feesPaid", money.transferFeesPaid],
    ["feesReceived", money.transferFeesReceived],
    ["movement", money.netCashMovement],
    ["closingRow", money.closingCash],
  ];
  return {
    title: t("seasonReview.finances.title"),
    columns: [t("analysis.standing.figure"), t("seasonReview.export.euros")],
    rows: rows.map(([key, value]) => [t(`seasonReview.export.${key}`), value]),
  };
}

/** A season review as an export: the same facts, in the same words. */
export function seasonReviewExport(ctx: ReviewContext): ExportDocument {
  const { review, competitionName, clubName, formatDate, t }: ReviewContext = ctx;
  const notes = [
    `${formatDate(review.startedOn)} – ${formatDate(review.endedOn)}`,
    ...(review.partialTenure && review.managerFrom
      ? [t("seasonReview.partialTenure", { date: formatDate(review.managerFrom) })]
      : []),
    ...(review.unavailable.length > 0
      ? [
          t("seasonReview.unavailable", {
            parts: review.unavailable.map((part) => t(`seasonReview.part.${part}`)).join(", "),
          }),
        ]
      : []),
    t("export.missing"),
  ];
  const sections = [
    league(ctx),
    said(
      t("seasonReview.objectives"),
      review.objectives.map(
        (o) =>
          `${t(`boardObjectives.objective.${o.objectiveType}`, { target: o.target })} — ${t(o.met ? "seasonReview.objectiveMet" : "seasonReview.objectiveMissed")}`,
      ),
    ),
    said(
      t("seasonReview.competitions"),
      review.competitions.map((c) =>
        competitionLine(ctx, c, competitionName(c.competitionId, c.name)),
      ),
    ),
    people(ctx),
    said(
      t("seasonReview.milestones"),
      review.milestones.map(
        (line) =>
          `${line.subjectName} ${milestoneSentence(line, { club: clubName(line.subjectId) || review.clubName, competition: competitionName(line.competitionId, "") }, t)} (${formatDate(line.date)})`,
      ),
    ),
    ...transfers(ctx),
    finances(ctx),
    said(t("seasonReview.squadTitle"), [
      t("seasonReview.squad", {
        arrived: review.squad.arrived,
        left: review.squad.left,
        promoted: review.squad.promotedFromAcademy,
      }),
    ]),
  ];
  return {
    title: `${t("seasonReview.title")} – ${t("seasonReview.subtitle", { club: review.clubName, season: review.season })}`,
    notes,
    sections: sections.filter(
      (section): section is ExportSection => section !== null && section.rows.length > 0,
    ),
  };
}
