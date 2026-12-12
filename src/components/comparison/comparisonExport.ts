import type { ExportDocument } from "../../lib/exports/exportTable";
import type { ComparedPlayer } from "../../services/analysisService";
import type { CompareRow } from "./comparisonRows";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** The table on screen, as an export: the same rows, values and notes. */
export function comparisonExport(
  players: ComparedPlayer[],
  rows: CompareRow[],
  notes: string[],
  today: string,
  t: TranslateFn,
): ExportDocument {
  return {
    title: players.map((p) => p.name).join(" – "),
    notes: [
      t("export.asOf", { date: today }),
      t("analysis.compare.seasonScope"),
      ...notes,
      t("export.missing"),
    ],
    sections: [
      {
        columns: [t("scouting.dossier.compareMeasure"), ...players.map((p) => p.name)],
        rows: rows.map((row) => [row.label, ...players.map((p) => row.text(p))]),
      },
    ],
  };
}
