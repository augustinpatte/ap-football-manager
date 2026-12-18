import { describe, expect, it } from "vitest";

import type { ComparedPlayer, PlayerRow } from "../../services/analysisService";
import { comparisonNotes } from "./comparisonNotes";
import { compareRows, standsOut } from "./comparisonRows";

const t = (key: string) => key;
const names = {
  club: (id: string) => id,
  competition: (id: string | null | undefined) => id ?? "",
  date: (d: string) => d,
};

const season = (family: "chain" | "spatial", accuracy: number): PlayerRow =>
  ({
    minutes: 900,
    detailMinutes: 900,
    passAccuracy: accuracy,
    passFamily: family,
    passSplit: [{ family, minutes: 900, completed: 80, attempted: 100, accuracy }],
    recentRatings: [],
    percentiles: [],
  }) as unknown as PlayerRow;

const player = (id: string, row: PlayerRow): ComparedPlayer =>
  ({
    playerId: id,
    name: id,
    position: "Midfielder",
    season: row,
    attributes: null,
  }) as unknown as ComparedPlayer;

const rowOf = (players: ComparedPlayer[]) =>
  compareRows(t, names, players).find((r) => r.key === "passAccuracy");

describe("the pass accuracy row of a comparison", () => {
  /**
   * Given two players whose passes follow different definitions (the classic chain log and every
   * pass of the managed engine),
   * Then no player is pointed out as having the best figure, each figure carries its own
   * definition, and the comparison says the definitions differ.
   */
  it("never sets a chain figure against a spatial one", () => {
    const players = [player("a", season("chain", 92)), player("b", season("spatial", 61))];
    const row = rowOf(players);
    expect(row).toBeDefined();
    expect(standsOut(row as never, players)).toBeNull();
    expect(row?.text(players[0])).toBe("92 (analysis.players.passDefinitionValue.chain)");
    expect(row?.text(players[1])).toBe("61 (analysis.players.passDefinitionValue.spatial)");
    expect(comparisonNotes(players, t)).toContain("analysis.compare.note.passDefinitions");
  });

  /** Given two players of one definition, Then the figures are compared as before and unlabelled. */
  it("compares players of one definition", () => {
    const players = [player("a", season("spatial", 80)), player("b", season("spatial", 60))];
    const row = rowOf(players);
    expect(standsOut(row as never, players)).toBe("a");
    expect(row?.text(players[0])).toBe("80");
    expect(comparisonNotes(players, t)).not.toContain("analysis.compare.note.passDefinitions");
  });
});
