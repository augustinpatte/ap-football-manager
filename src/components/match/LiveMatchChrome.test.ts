import { describe, expect, it } from "vitest";
import type { DirectorSnapshot } from "./liveDirector";
import { phaseLabelKey, playLabelKey } from "./LiveMatchChrome";

const at = (over: Partial<DirectorSnapshot>) =>
  ({
    status: "paused",
    frameState: "in_play",
    period: "first_half",
    playheadMs: 60_000,
    ...over,
  }) as DirectorSnapshot;

describe("what the live match calls a break", () => {
  /** Given each break of a tie, just reached or found in a reopened career, when shown, then it names the break and what comes next, the same both ways. */
  it.each([
    ["first_half", "match.halfTime", "match.liveView.startSecondHalf"],
    ["second_half", "match.liveView.beforeExtraTime", "match.liveView.startExtraTime"],
    ["extra_time_first", "match.extraTimeHalfTime", "match.liveView.startExtraTimeSecond"],
  ] as const)("after the %s", (period, phase, next) => {
    for (const status of ["break", "paused"] as const) {
      const snapshot = at({ status, frameState: "half_time", period });
      expect(phaseLabelKey(snapshot)).toBe(phase);
      expect(playLabelKey(snapshot)).toBe(next);
    }
  });

  /** Given a match paused in open play, before kick-off or running, when shown, then the button resumes, plays or pauses. */
  it("keeps resume, play and pause for everything else", () => {
    expect(playLabelKey(at({}))).toBe("match.interactive.resume");
    expect(playLabelKey(at({ playheadMs: 0 }))).toBe("match.interactive.play");
    expect(playLabelKey(at({ status: "playing" }))).toBe("match.pause");
    expect(playLabelKey(at({ status: "playing", frameState: "half_time" }))).toBe("match.pause");
  });
});
