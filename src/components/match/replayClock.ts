// The time of a stored replay: how an instant reads as a match minute, the moments worth jumping to, and the picture between two recorded frames. Pure.

import type { ReplayFrame } from "./m12Replay";
import type { FeedEntry, FeedKind } from "./replayDerived";

/**
 * The match minute at `time`, as the match report counts it: whole minutes played. A stored
 * recording runs without added time, so its clock and the match clock are the same; the report's
 * goal in the 94th minute is found at `94'` here.
 */
export function replayMinute(time: number): string {
  return `${Math.floor(time / 60_000)}'`;
}

/** A position in the recording as minutes and seconds: `45:07`. */
export function recordingTime(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1_000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** How much play is shown before a moment that is jumped to. */
export const RUN_UP_MS = 5_000;

const MOMENTS = new Set<FeedKind>([
  "goal",
  "ownGoal",
  "yellowCard",
  "secondYellow",
  "redCard",
  "secondHalfStart",
  "extraTimeStart",
  "shootoutScored",
  "shootoutMissed",
]);

/** The instants a jump lands on: a little before each goal, card and new period, in order. */
export function jumpTargets(feed: readonly FeedEntry[], start: number): number[] {
  const targets = feed
    .filter((entry) => MOMENTS.has(entry.kind))
    .map((entry) => Math.max(start, entry.t_ms - RUN_UP_MS));
  return [...new Set(targets)].sort((a, b) => a - b);
}

/** The next moment after `time`, if any. */
export function nextMoment(targets: readonly number[], time: number): number | undefined {
  return targets.find((target) => target > time);
}

/** Real time: pressing "previous" just after a jump goes to the moment before it, not to the same one. */
const PREVIOUS_GRACE_MS = 3_000;

export function previousMoment(
  targets: readonly number[],
  time: number,
  speed = 1,
): number | undefined {
  const grace = PREVIOUS_GRACE_MS * Math.max(1, speed);
  return targets.filter((target) => target < time - grace).pop();
}

/** A man or the ball further apart than this in two neighbouring frames was moved, not running. */
const JUMP_M = 12;

/**
 * The picture at `time`: the recorded frame at or before it, with the players and the ball moved
 * along the straight line to where the next frame records them (the live screen draws the same
 * way). The score, the ball holder and who is on the pitch are the recorded frame's own.
 */
export function pictureAt(frames: readonly ReplayFrame[], index: number, time: number) {
  const from = frames[index];
  const to = frames[index + 1];
  const span = to ? to.t_ms - from.t_ms : 0;
  const share = span > 0 ? Math.min(1, Math.max(0, (time - from.t_ms) / span)) : 0;
  if (!to || share === 0 || to.period !== from.period) return from;
  const between = <P extends { x: number; y: number }>(a: P, b: P): P =>
    Math.hypot(b.x - a.x, b.y - a.y) > JUMP_M
      ? a
      : { ...a, x: a.x + (b.x - a.x) * share, y: a.y + (b.y - a.y) * share };
  return {
    ...from,
    ball: {
      ...between(from.ball, to.ball),
      z: from.ball.z + (to.ball.z - from.ball.z) * share,
    },
    players: from.players.map((player, slot) => {
      const next = to.players[slot];
      return player.on_pitch && next.on_pitch ? between(player, next) : player;
    }),
  };
}
