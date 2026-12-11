import { describe, expect, it } from "vitest";
import contract from "../../lib/developmentAttributeOrder.contract.json";
import type { DevelopmentSample } from "../../services/playerDevelopmentService";
import {
  DEVELOPMENT_ATTRIBUTE_ORDER,
  GAP_DAYS,
  changeOf,
  chartRows,
  samplesInWindow,
  signed,
  trendOf,
  readingOf,
  yDomain,
} from "./PlayerProfileDevelopment.helpers";

const sample = (
  date: string,
  ovr: number,
  over: Partial<DevelopmentSample> = {},
): DevelopmentSample => ({
  date,
  kind: "monthly",
  clubId: "c1",
  onLoan: false,
  youth: false,
  ovr,
  technical: ovr,
  mental: ovr - 5,
  physical: ovr + 5,
  attributes: DEVELOPMENT_ATTRIBUTE_ORDER.map((_, i) => 40 + i),
  seasonMinutes: 0,
  seasonAppearances: 0,
  seasonInjuredDays: 0,
  marketValue: 1,
  assessedCeiling: null,
  ...over,
});

describe("development helpers", () => {
  /** Given samples out of order, then the window lists them oldest first and "year" is 12 months from the latest. */
  it("windows the readings", () => {
    const all = [sample("2026-09-01", 62), sample("2025-01-01", 50), sample("2026-01-01", 58)];
    expect(samplesInWindow(all, "all").map((s) => s.date)).toEqual([
      "2025-01-01",
      "2026-01-01",
      "2026-09-01",
    ]);
    expect(samplesInWindow(all, "year").map((s) => s.date)).toEqual(["2026-01-01", "2026-09-01"]);
  });

  /** Given a gap of months between readings, then the chart breaks the line there and invents no value. */
  it("breaks the line over a gap and never fills it", () => {
    const rows = chartRows(
      [sample("2026-01-01", 50), sample("2026-02-01", 52), sample("2026-08-01", 60)],
      ["ovr"],
    );
    expect(rows.map((r) => r.ovr)).toEqual([50, 52, null, 60]);
    const days = (Date.parse("2026-08-01") - Date.parse("2026-02-01")) / 86_400_000;
    expect(days).toBeGreaterThan(GAP_DAYS);
  });

  /** Given one reading, then there is no change to report; given two, first and latest are compared. */
  it("reports a change only between readings", () => {
    expect(changeOf([sample("2026-01-01", 50)], "ovr")).toBeNull();
    expect(changeOf([sample("2026-01-01", 50), sample("2026-06-01", 57)], "ovr")).toMatchObject({
      first: 50,
      latest: 57,
      delta: 7,
      firstDate: "2026-01-01",
    });
  });

  /** Given an individual attribute, then it is read by its place in the backend's order. */
  it("reads an attribute by its position", () => {
    expect(readingOf(sample("2026-01-01", 50), "attr:pace")).toBe(40);
    expect(readingOf(sample("2026-01-01", 50), "attr:reflexes")).toBe(58);
  });

  /** Given a fall, a rise and no change, then each is worded and signed, so colour is never the only signal. */
  it("signs and names a trend", () => {
    expect([signed(7), signed(-3), signed(0)]).toEqual(["+7", "−3", "0"]);
    expect([trendOf(2), trendOf(-2), trendOf(0)]).toEqual(["up", "down", "flat"]);
  });

  /** Given values near the top of the scale, then the axis stays inside 0-100 and is never a flat line. */
  it("keeps the axis within the scale", () => {
    const rows = chartRows([sample("2026-01-01", 98), sample("2026-02-01", 99)], ["ovr"]);
    const [low, high] = yDomain(rows, ["ovr"]);
    expect(low).toBeGreaterThanOrEqual(0);
    expect(high).toBeLessThanOrEqual(100);
    expect(high - low).toBeGreaterThanOrEqual(6);
  });

  /** Given the contract the backend's stored order is tested against, then the mirror is exactly it. */
  it("reads attributes in the stored order the backend and this contract share", () => {
    expect([...DEVELOPMENT_ATTRIBUTE_ORDER]).toEqual(contract.order);
    expect(new Set(contract.order).size).toBe(19);
  });

  /** Given a player sold and signed again within the gap limit, when the readings are drawn, then the
   *  line is broken at his return: the weeks between are not a measured stretch. */
  it("breaks the line at an arrival even when it follows soon after the last reading", () => {
    const rows = chartRows(
      [
        sample("2026-08-15", 70, { kind: "baseline" }),
        sample("2026-09-20", 72, { kind: "arrival" }),
        sample("2026-10-01", 73),
      ],
      ["ovr"],
    );
    expect(rows.map((row) => row.ovr)).toEqual([70, null, 72, 73]);
  });

  /** Given the first reading of a player, then an arrival with nothing before it is no break. */
  it("draws nothing before a first arrival", () => {
    const rows = chartRows([sample("2026-09-20", 72, { kind: "arrival" })], ["ovr"]);
    expect(rows.map((row) => row.ovr)).toEqual([72]);
  });
});
