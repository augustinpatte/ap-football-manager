import type {
  FastForwardDecisionKind,
  FastForwardResponse,
} from "../../services/fastForwardService";

export interface DecisionLine {
  key: string;
  kind: FastForwardDecisionKind;
  /** The player it is about, when it is about one the game still knows. */
  playerName?: string;
  /** How many separate decisions this line stands for. */
  count: number;
  firstDate?: string;
  lastDate?: string;
}

type Listed = { kind: FastForwardDecisionKind; id: string; params: Record<string, string> };

/**
 * One line for each thing asked about the same player: nineteen clubs asking for one player on loan
 * in three months are nineteen offers and one line that counts them, with the first and last day.
 * Decisions that name no player stay a line each. The order is that of the first of each.
 */
export function decisionLines(
  decisions: { decision: Listed; date?: string }[],
  players: Pick<FastForwardResponse["game"]["players"][number], "id" | "match_name">[],
): DecisionLine[] {
  const nameOf = new Map(players.map((player) => [player.id, player.match_name]));
  const lines = new Map<string, DecisionLine>();
  for (const { decision, date } of decisions) {
    const playerId = decision.params.player_id;
    const key = `${decision.kind}-${playerId ?? decision.id}`;
    const line = lines.get(key);
    if (line) {
      line.count += 1;
      line.lastDate = date;
    } else {
      lines.set(key, {
        key,
        kind: decision.kind,
        playerName: playerId === undefined ? undefined : nameOf.get(playerId),
        count: 1,
        firstDate: date,
        lastDate: date,
      });
    }
  }
  return [...lines.values()];
}

/** The day, or the first and the last, each as `day` writes it; nothing for a decision without one. */
export function datesOf(
  { firstDate, lastDate }: DecisionLine,
  day: (iso: string) => string,
): string {
  if (!firstDate) return "";
  return firstDate === lastDate || !lastDate
    ? day(firstDate)
    : `${day(firstDate)} – ${day(lastDate)}`;
}
