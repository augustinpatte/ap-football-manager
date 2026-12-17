import type { ExportDocument } from "../../lib/exports/exportTable";
import type { PlayerRow, PlayerStatistics } from "../../services/analysisService";
import { passDefinitionLabel, passSplitLines } from "./analysis.helpers";
import { PLAYER_COLUMNS } from "./playerColumns";
import { positionGroupKey } from "./positionKeys";
import type { AnalysisNames } from "./shared";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** Every player passing the filters, with the same columns as the table. */
export function playersExport(
  statistics: PlayerStatistics,
  rows: PlayerRow[],
  { title, filters }: { title: string; filters: string },
  names: AnalysisNames,
  today: string,
  t: TranslateFn,
): ExportDocument {
  return {
    title,
    notes: [
      t("export.asOf", { date: names.date(today) }),
      filters,
      t("analysis.players.coverage", {
        measured: statistics.measuredMatches,
        matches: statistics.matches,
      }),
      t("analysis.players.per90Note", { minutes: statistics.per90MinMinutes }),
      t("export.missing"),
      t("analysis.passNote"),
    ],
    sections: [
      {
        columns: [
          t("analysis.players.column.name"),
          t("analysis.players.column.position"),
          t("analysis.players.column.clubs"),
          ...PLAYER_COLUMNS.map((column) => t(`analysis.players.column.${column.key}`)),
          t("analysis.players.column.passDefinition"),
          t("analysis.players.column.passSplit"),
        ],
        rows: rows.map((row) => [
          row.name || t("common.unknown"),
          row.position ? t(positionGroupKey(row.position)) : null,
          row.teamIds.map(names.club).join(" / "),
          ...PLAYER_COLUMNS.map((column) => column.value(row)),
          passDefinitionLabel(t, row),
          row.passSplit.length > 0 ? passSplitLines(t, row.passSplit).join(" | ") : null,
        ]),
      },
    ],
  };
}
