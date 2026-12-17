import type { ComparedPlayer } from "../../services/analysisService";
import { normalisePosition } from "../../lib/positions";
import { RATE_MINUTES } from "../analysis/analysis.helpers";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** What makes the columns less comparable than they look, said above the table. */
export function comparisonNotes(players: ComparedPlayer[], t: TranslateFn): string[] {
  const notes: string[] = [];
  if (new Set(players.map((p) => normalisePosition(p.position))).size > 1) {
    notes.push(t("analysis.compare.note.positions"));
  }
  if (players.some((p) => (p.season?.minutes ?? 0) < RATE_MINUTES)) {
    notes.push(t("analysis.compare.note.sample"));
  }
  if (players.some((p) => p.attributes?.source === "scout")) {
    notes.push(t("analysis.compare.note.scouted"));
  }
  if (players.some((p) => !p.attributes)) {
    notes.push(t("analysis.compare.note.hidden"));
  }
  if (
    players.some((p) => p.season?.passesAttempted != null || (p.season?.passSplit.length ?? 0) > 0)
  ) {
    notes.push(t("analysis.passNote"));
  }
  const definitions = new Set(
    players.flatMap((p) => p.season?.passSplit.map((s) => s.family) ?? []),
  );
  if (definitions.size > 1) {
    notes.push(t("analysis.compare.note.passDefinitions"));
  }
  if (players.some((p) => p.retired)) {
    notes.push(t("analysis.compare.note.retired"));
  }
  return notes;
}
