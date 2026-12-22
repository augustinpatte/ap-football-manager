import { describe, expect, it } from "vitest";
import { parseM12Replay } from "./m12Replay";
import { conditionsAt } from "./replayDerived";

const view = (overrides: Record<string, unknown> = {}) =>
  JSON.stringify({
    view_version: 1,
    schema_version: 1,
    home_team: "h",
    away_team: "w",
    roster: ["a", "bench", "b"],
    events: [],
    frames: [
      {
        t: 0,
        period: "first_half",
        ball: [52.5, 34, 0.3],
        score: [0, 0],
        on_ball: 2,
        at: [[2.44, 34.41], null, [90, 12]],
        condition: [90, null, 91],
      },
      { t: 500, ball: [53, 34, 0], at: [[2.5, 34.4], null, null], score: [1, 0] },
    ],
    ...overrides,
  });

const framesOf = (source: string) => {
  const parsed = parseM12Replay(source);
  if (!parsed.ok) throw new Error(parsed.reason);
  return parsed.replay.frames;
};

describe("a replay in the backend's compact shape", () => {
  /** Given the compact shape, when it is opened, then it is the same model a stored document gives. */
  it("opens into the viewer's own frames", () => {
    expect(framesOf(view())[0]).toEqual({
      t_ms: 0,
      period: "first_half",
      ball: { x: 52.5, y: 34, z: 0.3 },
      score: { home: 0, away: 0 },
      players: [
        { x: 2.44, y: 34.41, on_pitch: true },
        { x: 0, y: 0, on_pitch: false },
        { x: 90, y: 12, on_pitch: true },
      ],
      possession: "b",
      extras: {
        agents: [
          { id: "a", cond: 90 },
          { id: "b", cond: 91 },
        ],
      },
    });
  });

  /** Given a frame that repeats nothing, when it is opened, then the period and conditions before it still hold. */
  it("carries on what a frame does not repeat", () => {
    const parsed = parseM12Replay(view());
    if (!parsed.ok) throw new Error(parsed.reason);
    const later = parsed.replay.frames[1];
    expect(later).toMatchObject({ period: "first_half", score: { home: 1, away: 0 } });
    expect(later.possession).toBeNull();
    expect(conditionsAt(parsed.replay, later).map((entry) => entry.condition)).toEqual([90, 91]);
  });

  /** Given another version of the shape, or damaged frames, when opened, then it is refused with its reason. */
  it("refuses another version and damaged frames", () => {
    expect(parseM12Replay(view({ view_version: 2 }))).toEqual({
      ok: false,
      reason: "unsupportedSchema",
    });
    const damaged = [
      [{ t: 0, ball: [0, 0, 0], at: [], score: [0, 0] }],
      [{ t: 0, period: "first_half", ball: [0, 0], at: [], score: [0, 0] }],
      [{ t: 0, period: "first_half", ball: [0, 0, 0], at: [["x", 1]], score: [0, 0] }],
    ];
    for (const frames of damaged) {
      expect(parseM12Replay(view({ frames }))).toEqual({ ok: false, reason: "malformed" });
    }
  });

  /** Given a frame that places a different number of players than the roster, when opened, then it is refused. */
  it("refuses a frame that does not match the roster", () => {
    const frame = { period: "first_half", ball: [0, 0, 0], score: [0, 0] };
    const frames = [
      { ...frame, t: 0, at: [null, null, null] },
      { ...frame, t: 500, at: [null, null] },
    ];
    expect(parseM12Replay(view({ frames }))).toEqual({ ok: false, reason: "inconsistentFrames" });
  });
});
