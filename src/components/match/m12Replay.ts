// Pure model of the M12 replay document (schema_version 1) shown by `M12ReplayViewer`.
// Nothing here simulates or invents data: a document that does not carry spatial frames is
// reported as such, never padded with made-up positions.

import { framesOfView, isReplayView, SUPPORTED_REPLAY_VIEW_VERSION } from "./replayView";

export type FramePlayer = {
  x: number;
  y: number;
  on_pitch: boolean;
};

/** What M12 records about one player on the pitch (`m11.replay_interval_ms`): `cond` is 0-100, 100 fresh. */
export type FrameAgent = { id: string; cond: number };

export type FrameExtras = { agents: FrameAgent[] };

export type ReplayFrame = {
  t_ms: number;
  period: string;
  ball: { x: number; y: number; z: number };
  score: { home: number; away: number };
  players: FramePlayer[];
  /** The player on the ball; absent while it is free or in flight. */
  possession?: string | null;
  /** Absent in a replay recorded before conditions were sampled. */
  extras?: FrameExtras | null;
};

export type ReplayEvent = {
  t_ms: number;
  type: string;
  period?: string;
  side?: string;
  scorer?: string;
  assist?: string | null;
  own_goal?: boolean;
  player?: string;
  player_off?: string;
  player_on?: string;
  colour?: string;
  outcome?: string;
  offender?: string;
  victim?: string;
  /** A shoot-out kick: who took it, and the tally of the shoot-out after it (or at its end). */
  taker?: string;
  team?: string;
  home_score?: number;
  away_score?: number;
  /** Where on the pitch it happened, in metres; a goal's is the goal line it crossed. */
  position?: { x: number; y: number };
};

/** The engine's own full-time totals for a side. */
export type TeamTotals = {
  possession_pct: number;
  shots: number;
  shots_on_target: number;
  corners: number;
  fouls: number;
  offsides: number;
  yellow_cards: number;
  red_cards: number;
};

export type PlayerTotals = {
  id: string;
  minutes_played: number;
  goals: number;
  assists: number;
  shots: number;
  distance_m: number;
  sprints: number;
};

export type Replay = {
  schema_version: number;
  home_team: string;
  away_team: string;
  roster: string[];
  frames: ReplayFrame[];
  events: ReplayEvent[];
  home_stats?: TeamTotals;
  away_stats?: TeamTotals;
  player_stats?: PlayerTotals[];
  /**
   * How many of the roster's first entries are the home squad, read from the document itself by
   * `inferHomeRosterSize` (the document does not say). Absent when its record does not decide it.
   */
  homeRosterSize?: number;
};

/** Why a stored document cannot be played. Each reason has its own player-facing message. */
export type ReplayRejection =
  | "unreadable"
  | "unsupportedSchema"
  | "noFrames"
  | "inconsistentFrames"
  | "malformed";

export type ReplayParseResult =
  | { ok: true; replay: Replay }
  | { ok: false; reason: ReplayRejection };

export const SUPPORTED_REPLAY_SCHEMA_VERSION = 1;

function isNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function isFramePlayer(value: unknown): value is FramePlayer {
  if (!value || typeof value !== "object") return false;
  const player = value as Partial<FramePlayer>;
  return isNumber(player.x) && isNumber(player.y) && typeof player.on_pitch === "boolean";
}

function isReplayFrame(value: unknown): value is ReplayFrame {
  if (!value || typeof value !== "object") return false;
  const frame = value as Partial<ReplayFrame>;
  return (
    isNumber(frame.t_ms) &&
    typeof frame.period === "string" &&
    !!frame.ball &&
    isNumber(frame.ball.x) &&
    isNumber(frame.ball.y) &&
    isNumber(frame.ball.z) &&
    !!frame.score &&
    isNumber(frame.score.home) &&
    isNumber(frame.score.away) &&
    Array.isArray(frame.players) &&
    frame.players.every(isFramePlayer)
  );
}

function isReplayEvent(value: unknown): value is ReplayEvent {
  if (!value || typeof value !== "object") return false;
  const event = value as Partial<ReplayEvent>;
  return isNumber(event.t_ms) && typeof event.type === "string";
}

function framesAreConsistent(frames: ReplayFrame[], rosterSize: number): boolean {
  return frames.every(
    (frame, index) =>
      frame.players.length === rosterSize && (index === 0 || frame.t_ms >= frames[index - 1].t_ms),
  );
}

export function parseM12Replay(source: string): ReplayParseResult {
  let parsed: unknown;
  try {
    parsed = JSON.parse(source);
  } catch {
    return { ok: false, reason: "unreadable" };
  }
  if (!parsed || typeof parsed !== "object") return { ok: false, reason: "unreadable" };
  const replay = parsed as Partial<Replay>;
  if (replay.schema_version !== SUPPORTED_REPLAY_SCHEMA_VERSION) {
    return { ok: false, reason: "unsupportedSchema" };
  }
  const { roster, events } = replay;
  let { frames } = replay;
  if (isReplayView(parsed) && Array.isArray(roster)) {
    if (parsed.view_version !== SUPPORTED_REPLAY_VIEW_VERSION) {
      return { ok: false, reason: "unsupportedSchema" };
    }
    const opened = framesOfView(frames, roster);
    if (!opened) return { ok: false, reason: "malformed" };
    frames = opened;
  }
  if (
    typeof replay.home_team !== "string" ||
    typeof replay.away_team !== "string" ||
    !Array.isArray(roster) ||
    !roster.every((player) => typeof player === "string") ||
    !Array.isArray(frames) ||
    !Array.isArray(events) ||
    !events.every(isReplayEvent)
  ) {
    return { ok: false, reason: "malformed" };
  }
  // A result with events but no recorded movement is a legitimate document (frame recording
  // can be off): say so instead of pretending the viewer failed.
  if (frames.length < 2) return { ok: false, reason: "noFrames" };
  if (!frames.every(isReplayFrame)) return { ok: false, reason: "malformed" };
  if (!framesAreConsistent(frames, roster.length)) {
    return { ok: false, reason: "inconsistentFrames" };
  }
  return {
    ok: true,
    replay: {
      schema_version: replay.schema_version,
      home_team: replay.home_team,
      away_team: replay.away_team,
      roster,
      frames,
      events,
      home_stats: replay.home_stats,
      away_stats: replay.away_stats,
      player_stats: Array.isArray(replay.player_stats) ? replay.player_stats : undefined,
      homeRosterSize: inferHomeRosterSize(roster, frames, events),
    },
  };
}

/**
 * How many of the roster's first entries are the home squad, from the document's own record, or
 * undefined when it does not decide. The roster lists the home squad and then the away squad (the
 * order the viewer has always relied on), but the squads need not be the same size, so halving it
 * misfiles players. Two things in the document say where the home squad ends:
 *
 * - at kick-off each side has eleven on the pitch, home first: the home squad ends after the
 *   eleventh player on the pitch and cannot reach past the twelfth;
 * - an event names the side of the player it is about: a home player's index is inside the home
 *   squad, an away player's outside it.
 *
 * The squad's bench sits between its last starter and the other side's first, and has no event to
 * place it, so the split is taken at the latest point the record allows (the away squad's first
 * starter). A record that contradicts itself claims nothing.
 */
export function inferHomeRosterSize(
  roster: string[],
  frames: ReplayFrame[],
  events: ReplayEvent[],
): number | undefined {
  let atLeast = 1;
  let atMost = roster.length - 1;
  const starters = frames[0]?.players.flatMap((player, index) => (player.on_pitch ? [index] : []));
  if (starters && starters.length === 22) {
    atLeast = Math.max(atLeast, starters[10] + 1);
    atMost = Math.min(atMost, starters[11]);
  }
  const indexOf = new Map(roster.map((id, index) => [id, index]));
  for (const event of events) {
    const actor = event.player ?? (event.own_goal ? undefined : event.scorer);
    const index = actor === undefined ? undefined : indexOf.get(actor);
    if (index === undefined) continue;
    if (event.side === "home") atLeast = Math.max(atLeast, index + 1);
    else if (event.side === "away") atMost = Math.min(atMost, index);
  }
  return atLeast <= atMost ? atMost : undefined;
}

/** The last frame recorded at or before `time` (frames are sorted by `t_ms`). */
export function frameAtOrBefore(frames: ReplayFrame[], time: number): ReplayFrame {
  let low = 0;
  let high = frames.length - 1;
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (frames[middle].t_ms <= time) low = middle;
    else high = middle - 1;
  }
  return frames[low];
}

export type PitchPlayer = {
  rosterIndex: number;
  playerId: string;
  side: "home" | "away";
  /** 1-based position within its own side's roster; a label, not the shirt number. */
  label: number;
  x: number;
  y: number;
};

/**
 * Which roster entries are the home side's. The replay document does not say, so an explicit set
 * of ids (from the game state) wins; then the split the document's own record decides
 * (`inferHomeRosterSize`); only when neither is known is the roster assumed home-first and split in
 * half, which holds only when both sides list the same number of players.
 */
export function homeRosterIndexes(
  roster: string[],
  homePlayerIds?: ReadonlySet<string>,
  homeRosterSize?: number,
): Set<number> {
  const home = new Set<number>();
  const split = homeRosterSize ?? roster.length / 2;
  roster.forEach((playerId, index) => {
    const isHome = homePlayerIds ? homePlayerIds.has(playerId) : index < split;
    if (isHome) home.add(index);
  });
  return home;
}

/** Players actually on the pitch in this frame, bench and sent-off players excluded. */
export function playersOnPitch(
  frame: ReplayFrame,
  roster: string[],
  homePlayerIds?: ReadonlySet<string>,
  homeRosterSize?: number,
): PitchPlayer[] {
  const home = homeRosterIndexes(roster, homePlayerIds, homeRosterSize);
  const counters = { home: 0, away: 0 };
  const result: PitchPlayer[] = [];
  frame.players.forEach((player, rosterIndex) => {
    const side = home.has(rosterIndex) ? "home" : "away";
    counters[side] += 1;
    if (!player.on_pitch) return;
    result.push({
      rosterIndex,
      playerId: roster[rosterIndex],
      side,
      label: counters[side],
      x: player.x,
      y: player.y,
    });
  });
  return result;
}
