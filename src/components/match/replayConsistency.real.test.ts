// FINAL15 C3: the internal consistency of a REAL M12 document: the events, the frames, the score,
// the players and the engine's own totals must tell one story. Skipped unless a replay exported by
// the engine is supplied (see replayDerived.real.test.ts for how); never run on a hand-built file.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

import {
  homeIdsOfRealReplay,
  missingEvidenceReason,
  realReplayEvidence,
} from "./realReplay.helpers";
import { parseM12Replay, playersOnPitch, type Replay, type ReplayEvent } from "./m12Replay";

const evidence = realReplayEvidence(
  (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env ?? {},
);
const path = evidence.path;
const missing = missingEvidenceReason(evidence);

// The release gate requires the replay: a missing one is a failure here, never a skipped suite.
describe.runIf(missing !== null)("the required real replay", () => {
  it("is supplied", () => {
    throw new Error(missing ?? "");
  });
});

function load(): { replay: Replay; homeIds: Set<string> } {
  const parsed = parseM12Replay(readFileSync(path as string, "utf-8"));
  if (!parsed.ok) throw new Error(`the real replay was rejected: ${parsed.reason}`);
  return {
    replay: parsed.replay,
    homeIds: homeIdsOfRealReplay(parsed.replay, path as string),
  };
}

const goalsOf = (replay: Replay): ReplayEvent[] => replay.events.filter((e) => e.type === "goal");

describe.skipIf(!path)("a real M12 document tells one story", () => {
  /**
   * Given the real events and frames
   * When the goals are counted per side (an own goal's `side` is the side it is credited to; the
   * scorer is a player of the other side)
   * Then they equal the last frame's score, the document's score and the sum of the players' goals
   * (own goals aside: they score for a side and for no player).
   */
  it("agrees on the score everywhere it is stated", () => {
    const { replay } = load();
    const last = replay.frames[replay.frames.length - 1];
    const count = { home: 0, away: 0 };
    for (const goal of goalsOf(replay)) {
      count[goal.side === "home" ? "home" : "away"] += 1;
    }
    expect(count).toEqual(last.score);
    // The parsed replay drops the document's own `score`, so it is read from the file.
    const stated = JSON.parse(readFileSync(path as string, "utf-8")).score;
    expect(stated).toEqual(last.score);
    const playerGoals = (replay.player_stats ?? []).reduce((sum, p) => sum + p.goals, 0);
    // An own goal is on the scoreboard and in nobody's goal tally.
    const ownGoals = goalsOf(replay).filter((goal) => goal.own_goal).length;
    expect(playerGoals).toBe(count.home + count.away - ownGoals);
  });

  /**
   * Given every goal event
   * When the frame score is followed through the match
   * Then it rises by exactly one, for the scoring side, at the first frame after the goal.
   */
  it("moves the frame score by one, for the right side, when a goal happens", () => {
    const { replay } = load();
    const goals = goalsOf(replay);
    const steps: { t: number; side: "home" | "away" }[] = [];
    for (let i = 1; i < replay.frames.length; i += 1) {
      const before = replay.frames[i - 1].score;
      const after = replay.frames[i].score;
      if (after.home !== before.home || after.away !== before.away) {
        expect(after.home + after.away).toBe(before.home + before.away + 1);
        steps.push({ t: replay.frames[i].t_ms, side: after.home > before.home ? "home" : "away" });
      }
    }
    expect(steps).toHaveLength(goals.length);
    const interval = replay.frames[1].t_ms - replay.frames[0].t_ms;
    goals.forEach((goal, index) => {
      expect(steps[index].side).toBe(goal.side as "home" | "away");
      expect(steps[index].t - goal.t_ms).toBeGreaterThanOrEqual(0);
      expect(steps[index].t - goal.t_ms).toBeLessThanOrEqual(interval);
    });
  });

  /**
   * Given every event that names a player
   * When the names are checked against the roster and the side that did it
   * Then each one is on the roster and on the side the event says; an own goal is the exception
   * that proves it: its `side` is the side credited and its scorer is on the other one.
   */
  it("names only players on the roster, on the side the event says", () => {
    const { replay, homeIds } = load();
    const roster = new Set(replay.roster);
    for (const event of replay.events) {
      for (const name of [event.scorer, event.assist, event.player, event.offender, event.victim]) {
        if (name) expect(roster.has(name), `${event.type} names ${name}`).toBe(true);
      }
      if ((event.type === "goal" || event.type === "card") && event.side) {
        const named = (event.scorer ?? event.player) as string;
        const onSide = homeIds.has(named) ? "home" : "away";
        const expected =
          event.type === "goal" && event.own_goal
            ? event.side === "home"
              ? "away"
              : "home"
            : event.side;
        expect(onSide, `${event.type} at ${event.t_ms} by ${named}`).toBe(expected);
      }
    }
  });

  /**
   * Given the frames and the events
   * When their clocks are read
   * Then both run forward, frames at a constant interval, and the periods never go back.
   */
  it("keeps a forward timeline: constant frame interval, ordered events and periods", () => {
    const { replay } = load();
    const interval = replay.frames[1].t_ms - replay.frames[0].t_ms;
    expect(interval).toBeGreaterThan(0);
    replay.frames.forEach((frame, i) => {
      if (i > 0) expect(frame.t_ms - replay.frames[i - 1].t_ms).toBe(interval);
    });
    replay.events.forEach((event, i) => {
      if (i > 0) expect(event.t_ms).toBeGreaterThanOrEqual(replay.events[i - 1].t_ms);
    });
    // Regulation, then extra time when the tie was level; a shootout's kicks are events of the
    // last period played, not a period of their own.
    const order = ["first_half", "second_half", "extra_time_first", "extra_time_second"];
    const seen = replay.frames.map((f) => order.indexOf(f.period));
    expect(seen.every((rank, i) => rank >= 0 && (i === 0 || rank >= seen[i - 1]))).toBe(true);
  });

  /**
   * Given the cards in the events
   * When they are counted by side
   * Then they equal the engine's own yellow and red totals.
   */
  it("counts the cards its own totals count", () => {
    const { replay } = load();
    for (const side of ["home", "away"] as const) {
      const cards = replay.events.filter((e) => e.type === "card" && e.side === side);
      const totals = replay[`${side}_stats`];
      expect(cards.filter((c) => c.colour === "yellow")).toHaveLength(totals?.yellow_cards ?? -1);
      expect(cards.filter((c) => c.colour === "red")).toHaveLength(totals?.red_cards ?? -1);
    }
  });

  /**
   * Given a match with no sending-off, no injury that ended a player's match and no recorded
   * substitution
   * When the players on the pitch are counted at every frame
   * Then eleven a side are on it throughout, and whenever the document records a substitution
   * the player who goes off was on the pitch and the one who comes on is on it afterwards.
   * A side that lost a player to a red card or an injury he could not play on from, with no
   * substitution, ends with that many fewer: the replay says so, so the count must agree.
   */
  it("keeps eleven a side, and any recorded substitution is coherent", () => {
    const { replay, homeIds } = load();
    const reds = replay.events.filter((e) => e.type === "card" && e.colour === "red").length;
    const substitutions = replay.events.filter((e) => e.player_off && e.player_on);
    const ended = replay.events.filter(
      (e) =>
        (e.type === "card" && e.colour === "red") ||
        (e.type === "injury" && (e as { can_continue?: boolean }).can_continue === false),
    );
    if (reds === 0 && ended.length === 0 && substitutions.length === 0) {
      for (const frame of replay.frames) {
        const on = playersOnPitch(frame, replay.roster, homeIds);
        expect(on.filter((p) => p.side === "home")).toHaveLength(11);
        expect(on.filter((p) => p.side === "away")).toHaveLength(11);
      }
    } else if (substitutions.length === 0) {
      const last = playersOnPitch(replay.frames[replay.frames.length - 1], replay.roster, homeIds);
      for (const side of ["home", "away"] as const) {
        const lost = ended.filter((e) => e.side === side).length;
        expect(last.filter((p) => p.side === side)).toHaveLength(11 - lost);
      }
    }
    for (const sub of substitutions) {
      const earlier = replay.frames.filter((f) => f.t_ms < sub.t_ms);
      const before = earlier[earlier.length - 1];
      const after = replay.frames.find((f) => f.t_ms > sub.t_ms);
      const index = (id?: string) => replay.roster.indexOf(id ?? "");
      expect(before?.players[index(sub.player_off)].on_pitch).toBe(true);
      expect(after?.players[index(sub.player_on)].on_pitch).toBe(true);
    }
    // Recorded here so a reader of the report knows what this document did and did not exercise.
    console.info(
      `[real replay] substitutions recorded: ${substitutions.length}; sendings-off: ${reds}`,
    );
  });
});
