import type { ComparedPlayer } from "../../services/analysisService";
import { canonicalPosition } from "../../lib/positions";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

const GROUPS: Array<[RegExp, string]> = [
  [/Goalkeeper/, "goalkeeper"],
  [/Back|Defender/, "defender"],
  [/Midfield/, "midfielder"],
  [/Forward|Winger|Striker/, "forward"],
];

function group(position: string): string {
  const name = canonicalPosition(position);
  return GROUPS.find(([pattern]) => pattern.test(name))?.[1] ?? name;
}

/** What makes the columns less comparable than they look, said above the table. */
export function comparisonNotes(players: ComparedPlayer[], t: TranslateFn): string[] {
  const notes: string[] = [];
  if (new Set(players.map((p) => group(p.position))).size > 1) {
    notes.push(t("analysis.compare.note.positions"));
  }
  if (players.some((p) => (p.season?.minutes ?? 0) < 270)) {
    notes.push(t("analysis.compare.note.sample"));
  }
  if (players.some((p) => p.attributes?.source === "scout")) {
    notes.push(t("analysis.compare.note.scouted"));
  }
  if (players.some((p) => !p.attributes)) {
    notes.push(t("analysis.compare.note.hidden"));
  }
  if (players.some((p) => p.retired)) {
    notes.push(t("analysis.compare.note.retired"));
  }
  return notes;
}
