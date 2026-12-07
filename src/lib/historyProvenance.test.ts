import { describe, expect, it } from "vitest";

import { factualRecords, isFactualRecord } from "./historyProvenance";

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
