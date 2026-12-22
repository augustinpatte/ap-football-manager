import { describe, expect, it } from "vitest";
import { datesOf, decisionLines } from "./decisionGroups";

const players = [
  { id: "p1", match_name: "A. Silva" },
  { id: "p2", match_name: "B. Costa" },
];
const request = (id: string, player_id: string, date: string) => ({
  date,
  decision: { kind: "incoming_loan_offer" as const, id, params: { player_id } },
});

const day = (iso: string) => `<${iso}>`;

describe("the decisions of a finished run", () => {
  /** Given many clubs asking for one player and one for another, when listed, then each player has one line that counts his offers. */
  it("counts the offers for one player on one line", () => {
    const lines = decisionLines(
      [
        request("o1", "p1", "2026-07-01"),
        request("o2", "p2", "2026-07-03"),
        request("o3", "p1", "2026-07-04"),
        request("o4", "p1", "2026-09-24"),
      ],
      players,
    );
    expect(lines.map((line) => [line.playerName, line.count, datesOf(line, day)])).toEqual([
      ["A. Silva", 3, "<2026-07-01> – <2026-09-24>"],
      ["B. Costa", 1, "<2026-07-03>"],
    ]);
  });

  /** Given a bid and a loan request for the same player, when listed, then they stay two lines. */
  it("keeps different kinds of offer for one player apart", () => {
    const loan = request("o1", "p1", "2026-07-01");
    const bid = {
      date: "2026-07-02",
      decision: { ...loan.decision, kind: "incoming_transfer_offer" as const, id: "o2" },
    };
    expect(decisionLines([loan, bid], players)).toHaveLength(2);
  });

  /** Given proposals that name no player, when listed, then none is folded into another. */
  it("keeps a line for each decision that names no player", () => {
    const proposal = (id: string) => ({
      decision: { kind: "delegation_proposal" as const, id, params: {} },
    });
    const lines = decisionLines([proposal("a"), proposal("b")], players);
    expect(lines.map((line) => [line.count, datesOf(line, day)])).toEqual([
      [1, ""],
      [1, ""],
    ]);
  });
});
