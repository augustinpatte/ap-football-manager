// The shape the backend hands a stored replay over in (`ofm_core::replay_view`): positions as
// arrays by roster index, and the period, the score and the conditions only where they change. It
// is opened here into the one replay model the viewer knows, so nothing past this file cares which
// of the two shapes a replay arrived in.

import type { FrameExtras, FramePlayer, ReplayFrame } from "./m12Replay";

export const SUPPORTED_REPLAY_VIEW_VERSION = 1;

interface ViewFrame {
  t: number;
  period?: string;
  ball: [number, number, number];
  score?: [number, number];
  on_ball?: number;
  at: ([number, number] | null)[];
  condition?: (number | null)[];
}

const isNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value);

const isPoint = (value: unknown, length: number): boolean =>
  Array.isArray(value) && value.length === length && value.every(isNumber);

function isViewFrame(value: unknown): value is ViewFrame {
  if (!value || typeof value !== "object") return false;
  const frame = value as Partial<ViewFrame>;
  return (
    isNumber(frame.t) &&
    isPoint(frame.ball, 3) &&
    Array.isArray(frame.at) &&
    frame.at.every((place) => place === null || isPoint(place, 2)) &&
    (frame.period === undefined || typeof frame.period === "string") &&
    (frame.score === undefined || isPoint(frame.score, 2)) &&
    (frame.on_ball === undefined || isNumber(frame.on_ball)) &&
    (frame.condition === undefined || Array.isArray(frame.condition))
  );
}

/** Whether a parsed document is in this shape, whatever its version. */
export function isReplayView(document: object): document is { view_version: unknown } {
  return "view_version" in document;
}

/** One object for everyone who is off the pitch: a match has a quarter of a million of them. */
const OFF_THE_PITCH: FramePlayer = Object.freeze({ x: 0, y: 0, on_pitch: false });

/**
 * The frames in the viewer's own model, or `null` when they are not what this version writes (the
 * first one has to say the period and the score).
 */
export function framesOfView(frames: unknown, roster: readonly string[]): ReplayFrame[] | null {
  if (!Array.isArray(frames)) return null;
  const opened: ReplayFrame[] = [];
  let period: string | undefined;
  let score: ReplayFrame["score"] | undefined;
  let extras: FrameExtras | null = null;
  for (const frame of frames as unknown[]) {
    if (!isViewFrame(frame)) return null;
    period = frame.period ?? period;
    if (frame.score) score = { home: frame.score[0], away: frame.score[1] };
    if (frame.condition) {
      extras = {
        agents: frame.condition.flatMap((cond, index) =>
          isNumber(cond) && roster[index] !== undefined ? [{ id: roster[index], cond }] : [],
        ),
      };
    }
    if (period === undefined || !score) return null;
    opened.push({
      t_ms: frame.t,
      period,
      ball: { x: frame.ball[0], y: frame.ball[1], z: frame.ball[2] },
      score,
      players: frame.at.map((place) =>
        place ? { x: place[0], y: place[1], on_pitch: true } : OFF_THE_PITCH,
      ),
      possession: frame.on_ball === undefined ? null : roster[frame.on_ball],
      extras,
    });
  }
  return opened;
}
