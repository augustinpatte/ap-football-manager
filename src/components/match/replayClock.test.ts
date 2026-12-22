import { describe, expect, it } from "vitest";
import type { ReplayFrame } from "./m12Replay";
import {
  jumpTargets,
  nextMoment,
  pictureAt,
  previousMoment,
  recordingTime,
  replayMinute,
} from "./replayClock";
import type { FeedEntry } from "./replayDerived";

const entry = (t_ms: number, kind: FeedEntry["kind"]): FeedEntry => ({ t_ms, kind });

function frame(t_ms: number, x: number, extra: Partial<ReplayFrame> = {}): ReplayFrame {
  return {
    t_ms,
    period: "first_half",
    ball: { x, y: 10, z: 0 },
    score: { home: 0, away: 0 },
    players: [{ x, y: 20, heading: 0, on_pitch: true }],
    ...extra,
  } as ReplayFrame;
}

describe("the replay's time", () => {
  /** Given a goal the report puts in the 94th minute, when its instant is read, then the replay says 94' too. */
  it("counts minutes as the match report does", () => {
    expect(replayMinute(5_641_100)).toBe("94'");
    expect(replayMinute(0)).toBe("0'");
  });

  /** Given positions in the recording, when shown, then they read as minutes and seconds. */
  it("reads a position in minutes and seconds", () => {
    expect(recordingTime(0)).toBe("0:00");
    expect(recordingTime(2_707_900)).toBe("45:07");
    expect(recordingTime(7_200_000)).toBe("120:00");
  });
});

describe("the moments of a replay", () => {
  const targets = jumpTargets(
    [
      entry(0, "kickoff"),
      entry(2_000, "yellowCard"),
      entry(60_000, "corner"),
      entry(600_000, "goal"),
      entry(604_000, "redCard"),
      entry(2_700_000, "secondHalfStart"),
    ],
    0,
  );

  /** Given a feed, when the jumps are listed, then each goal, card and new period has one with a run-up, and a corner none. */
  it("lands five seconds before goals, cards and new periods, never before kick-off", () => {
    expect(targets).toEqual([0, 595_000, 599_000, 2_695_000]);
  });

  /** Given an instant between two moments, when next and previous are asked, then the neighbours answer. */
  it("finds the next and the previous moment", () => {
    expect(nextMoment(targets, 100_000)).toBe(595_000);
    expect(nextMoment(targets, 2_695_000)).toBeUndefined();
    expect(previousMoment(targets, 1_000_000)).toBe(599_000);
    expect(previousMoment(targets, 0)).toBeUndefined();
  });

  /** Given a jump made a second ago at 16×, when previous is pressed again, then it goes further back, not to the same moment. */
  it("goes further back when previous is pressed twice, at any speed", () => {
    expect(previousMoment(targets, 599_000 + 1_000)).toBe(595_000);
    expect(previousMoment(targets, 2_695_000 + 16_000, 16)).toBe(599_000);
  });
});

describe("the picture between two recorded frames", () => {
  /** Given two frames, when asked halfway, then men and ball are halfway and the score is the earlier frame's. */
  it("moves players and ball along the line between the frames", () => {
    const frames = [frame(0, 10), frame(500, 14, { score: { home: 1, away: 0 } })];
    const picture = pictureAt(frames, 0, 250);
    expect(picture.ball.x).toBe(12);
    expect(picture.players[0].x).toBe(12);
    expect(picture.score).toEqual({ home: 0, away: 0 });
  });

  /** Given a restart that moved everyone, a new period or the last frame, when asked in between, then nobody glides across the pitch. */
  it("does not slide anyone across a jump, a period or the end", () => {
    expect(pictureAt([frame(0, 10), frame(500, 60)], 0, 250).ball.x).toBe(10);
    const halves = [frame(0, 10), frame(500, 12, { period: "second_half" })];
    expect(pictureAt(halves, 0, 250)).toBe(halves[0]);
    expect(pictureAt(halves, 1, 900)).toBe(halves[1]);
  });
});
