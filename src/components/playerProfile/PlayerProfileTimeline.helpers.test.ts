import { describe, expect, it } from "vitest";
import type { TimelineEntry } from "../../services/playerTimelineService";
import {
  categoryOf,
  filterEntries,
  isKnownKind,
  newestFirst,
} from "./PlayerProfileTimeline.helpers";

const entry = (key: string, kind: string, date: string): TimelineEntry => ({
  key,
  source: "milestone",
  kind,
  date,
  season: 2026,
  precision: "day",
  clubId: "c1",
  competitionId: "",
  fixtureId: "",
  value: 0,
  detail: "",
});

describe("timeline helpers", () => {
  /** Given entries with equal dates, when listed newest first, then the order is stable by key. */
  it("lists newest first and breaks ties by key", () => {
    const listed = newestFirst([
      entry("b", "firstGoal", "2026-09-01"),
      entry("a", "firstAppearance", "2026-09-01"),
      entry("c", "hatTrick", "2026-10-01"),
    ]);
    expect(listed.map((e) => e.key)).toEqual(["c", "a", "b"]);
  });

  /** Given every kind the backend writes, then each belongs to exactly one filter. */
  it("puts each kind in a filter", () => {
    expect(categoryOf("firstGoal")).toBe("matches");
    expect(categoryOf("majorInjury")).toBe("injuries");
    expect(categoryOf("returnFromInjury")).toBe("injuries");
    expect(categoryOf("trophyWon")).toBe("honours");
    expect(categoryOf("returnToClub")).toBe("club");
    expect(categoryOf("retirement")).toBe("squad");
  });

  /** Given a filter, then only its entries remain, and "all" keeps everything. */
  it("filters by category", () => {
    const all = [entry("a", "firstGoal", "2026-09-01"), entry("b", "majorInjury", "2026-09-02")];
    expect(filterEntries(all, "injuries").map((e) => e.key)).toEqual(["b"]);
    expect(filterEntries(all, "all")).toHaveLength(2);
  });

  /** Given a kind a newer backend invented, then the screen does not word it. */
  it("does not know a kind it has no sentence for", () => {
    expect(isKnownKind("firstGoal")).toBe(true);
    expect(isKnownKind("somethingNew")).toBe(false);
  });
});
