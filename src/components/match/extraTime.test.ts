import { describe, expect, it } from "vitest";
import type { CompactMatchReportData } from "../../store/types";
import contract from "./extraTime.contract.json";
import { wentToExtraTime } from "./extraTime";

const report = (
  total_minutes: number,
  extra_time_played?: boolean | null,
): Pick<CompactMatchReportData, "total_minutes" | "extra_time_played"> => ({
  total_minutes,
  extra_time_played,
});

describe("wentToExtraTime", () => {
  /**
   * Given a regulation match whose stoppage time ran to 104 minutes and whose report says no
   *       extra time was played
   * When the post-match page asks
   * Then it is not extra time: the recorded flag decides, not the clock.
   */
  it("trusts the recorded flag over a long clock", () => {
    expect(wentToExtraTime(report(104, false))).toBe(false);
  });

  /**
   * Given a report that recorded extra time
   * When asked
   * Then it is extra time, whatever the clock shows.
   */
  it("reads a recorded extra time as extra time", () => {
    expect(wentToExtraTime(report(121, true))).toBe(true);
  });

  /**
   * Given a report saved before the flag existed
   * When asked
   * Then only a clock regulation cannot reach (120 or more) claims extra time, as the Rust
   *      CompactMatchReport::went_to_extra_time does; a shorter clock is not claimed to be it.
   */
  it("claims extra time for a legacy report only when the clock proves it", () => {
    expect(wentToExtraTime(report(124))).toBe(true);
    expect(wentToExtraTime(report(null as unknown as number, null))).toBe(false);
    expect(wentToExtraTime(report(104))).toBe(false);
    expect(wentToExtraTime(report(104, null))).toBe(false);
  });

  /**
   * Given no stored report at all
   * When asked
   * Then no claim is made.
   */
  it("makes no claim without a report", () => {
    expect(wentToExtraTime(undefined)).toBe(false);
    expect(wentToExtraTime(null)).toBe(false);
  });
});

describe("the mirror and the Rust rule", () => {
  /**
   * Given the shared cases the Rust CompactMatchReport::went_to_extra_time is also tested against
   * When each is asked of the frontend mirror
   * Then the answer is the case's, so the threshold and the precedence of the recorded flag cannot
   *      drift apart silently.
   */
  it("answers as the shared contract says for every case", () => {
    for (const c of contract.cases) {
      expect(wentToExtraTime(c), JSON.stringify(c)).toBe(c.expected);
    }
  });
});
