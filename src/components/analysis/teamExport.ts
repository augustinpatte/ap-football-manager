import type { ExportDocument } from "../../lib/exports/exportTable";
import type { AnalysisQuery, Summary, TeamAnalysis } from "../../services/teamAnalysisService";
import { figure, percent } from "./analysis.helpers";
import type { AnalysisNames } from "./shared";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

const SUMMARY_ROWS: Array<[string, (s: Summary) => number | null]> = [
  ["analysis.split.played", (s) => s.played],
  ["analysis.export.wins", (s) => s.wins],
  ["analysis.export.draws", (s) => s.draws],
  ["analysis.export.losses", (s) => s.losses],
  ["analysis.rankings.goalsFor", (s) => s.goalsForPerMatch],
  ["analysis.rankings.goalsAgainst", (s) => s.goalsAgainstPerMatch],
  ["analysis.rankings.points", (s) => s.pointsPerLeagueMatch],
  ["analysis.export.measured", (s) => s.detail.measuredMatches],
  ["analysis.detail.shotsPerMatch", (s) => s.detail.shotsPerMatch],
  ["analysis.detail.conversion", (s) => s.detail.conversion],
  ["analysis.detail.accuracy", (s) => s.detail.accuracy],
  ["analysis.export.possessionPercent", (s) => s.detail.possession],
  ["analysis.export.passAccuracyPercent", (s) => s.detail.passAccuracy],
  ["analysis.detail.tacklesPerMatch", (s) => s.detail.tacklesPerMatch],
  ["analysis.detail.interceptionsPerMatch", (s) => s.detail.interceptionsPerMatch],
];

/** What the team screen shows for this question, as an export. */
export function teamExport(
  analysis: TeamAnalysis,
  query: AnalysisQuery,
  names: AnalysisNames,
  today: string,
  t: TranslateFn,
): ExportDocument {
  const competition = query.competitionId
    ? names.competition(query.competitionId)
    : t(`analysis.competition.${query.competition}`);
  const venue = t(`analysis.venue.${query.venue}`);
  const window = query.last ? t(`analysis.window.${query.last}`) : t("analysis.window.all");
  const standing = analysis.standing;
  return {
    title: `${names.club(analysis.teamId)} – ${t("analysis.title")} ${analysis.season}`,
    notes: [
      t("export.asOf", { date: names.date(today) }),
      `${t("analysis.season.label")}: ${analysis.season} · ${competition} · ${venue} · ${window}`,
      t("analysis.export.ratios"),
      t("export.missing"),
      t("analysis.passNote"),
      // Passes of two definitions are never one figure: each is written out, as on the screen.
      ...((analysis.summary.detail.passSplit ?? []).length > 1
        ? (analysis.summary.detail.passSplit ?? []).map((split) =>
            t(`analysis.detail.passSplit.${split.family}`, {
              matches: split.matches,
              perMatch: split.perMatch === null ? "–" : figure(split.perMatch),
              accuracy: split.accuracy === null ? "–" : percent(split.accuracy),
            }),
          )
        : []),
    ],
    sections: [
      {
        title: t("analysis.split.title"),
        columns: [
          t("analysis.standing.figure"),
          t("analysis.export.selection"),
          t("analysis.venue.home"),
          t("analysis.venue.away"),
        ],
        rows: SUMMARY_ROWS.map(([key, read]) => [
          t(key),
          read(analysis.summary),
          read(analysis.home),
          read(analysis.away),
        ]),
      },
      {
        title: t("analysis.standing.title"),
        columns: [
          t("analysis.standing.figure"),
          t("analysis.standing.value"),
          t("analysis.standing.rank"),
          t("analysis.export.compared"),
        ],
        rows: (standing?.ranks ?? []).map((rank) => [
          t(`analysis.standing.metric.${rank.metric}`),
          rank.value,
          rank.rank,
          rank.of,
        ]),
      },
      {
        title: t("analysis.matches.title"),
        columns: ["date", "opponent", "venue", "result", "competition", "shots", "possession"].map(
          (column) => t(`analysis.matches.${column}`),
        ),
        rows: analysis.matches.map((match) => [
          match.date,
          names.club(match.opponentId),
          t(match.home ? "analysis.venue.home" : "analysis.venue.away"),
          `${match.goalsFor}–${match.goalsAgainst}`,
          match.competitionId
            ? names.competition(match.competitionId)
            : t(`analysis.kind.${match.competition}`),
          match.shots,
          match.possession,
        ]),
      },
    ],
  };
}
