import { describe, expect, it } from "vitest";

import contract from "./historyProvenance.contract.json";
import { factualRecords, isFactualRecord } from "./historyProvenance";
import type { RecordOrigin } from "../store/types";

describe("isFactualRecord", () => {
  /**
   * Given each origin a record can carry, and one with none
   * When asked whether it may be presented as fact
   * Then a played or fictional-world record may; an invented, unverified or unmarked one may not.
   */
  it("presents only recorded and generated records as fact", () => {
    expect(isFactualRecord({ origin: "Recorded" })).toBe(true);
    expect(isFactualRecord({ origin: "Generated" })).toBe(true);
    expect(isFactualRecord({ origin: "Invented" })).toBe(false);
    expect(isFactualRecord({ origin: "Unverified" })).toBe(false);
    expect(isFactualRecord({})).toBe(false);
  });

  it("keeps order and drops the rest", () => {
    const rows = [
      { season: 1, origin: "Invented" as const },
      { season: 2, origin: "Recorded" as const },
      { season: 3, origin: "Generated" as const },
    ];
    expect(factualRecords(rows).map((r) => r.season)).toEqual([2, 3]);
  });
});

describe("the policy and the Rust rule", () => {
  /**
   * Given the contract file the Rust RecordOrigin rule is also tested against
   * When each listed origin is asked
   * Then the frontend answers as the contract says, so the two cannot drift apart silently.
   */
  it("answers as the shared contract says for every origin", () => {
    for (const origin of contract.presentedAsFact) {
      expect(isFactualRecord({ origin: origin as RecordOrigin })).toBe(true);
    }
    for (const origin of contract.notPresentedAsFact) {
      expect(isFactualRecord({ origin: origin as RecordOrigin })).toBe(false);
    }
  });
});
