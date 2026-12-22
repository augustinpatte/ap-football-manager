// The compact shape against the stored document of the same real match (see replayDerived.real.test.ts
// for how one is made; the exporter writes `<file>.view.json` beside it).

import { existsSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { type Replay, parseM12Replay } from "./m12Replay";
import { realReplayEvidence } from "./realReplay.helpers";

const { path, required } = realReplayEvidence(
  (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env ?? {},
);
const viewPath = `${path}.view.json`;

function opened(file: string): Replay {
  const parsed = parseM12Replay(readFileSync(file, "utf-8"));
  if (!parsed.ok) throw new Error(parsed.reason);
  return parsed.replay;
}

describe.skipIf(!required && !existsSync(viewPath))("the compact shape of a real match", () => {
  /** Given one real match in both shapes, when both are opened, then the viewer has the same match. */
  it("shows exactly what the stored document records", () => {
    const stored = opened(path as string);
    const { frames, ...rest } = opened(viewPath);
    const { frames: recorded, ...storedRest } = stored;
    expect(rest).toEqual(storedRest);
    expect(frames).toHaveLength(recorded.length);
    let conditions: unknown = null;
    const different = recorded.findIndex((frame, index) => {
      const shown = frames[index];
      if (frame.extras) conditions = frame.extras.agents.map(({ id, cond }) => [id, cond]);
      const shownConditions = shown.extras?.agents.map(({ id, cond }) => [id, cond]) ?? null;
      const sorted = (list: unknown) => (Array.isArray(list) ? [...list].sort() : list);
      return (
        shown.t_ms !== frame.t_ms ||
        shown.period !== frame.period ||
        shown.ball.x !== frame.ball.x ||
        shown.ball.y !== frame.ball.y ||
        shown.ball.z !== frame.ball.z ||
        shown.score.home !== frame.score.home ||
        shown.score.away !== frame.score.away ||
        (shown.possession ?? null) !== (frame.possession ?? null) ||
        JSON.stringify(sorted(shownConditions)) !== JSON.stringify(sorted(conditions)) ||
        shown.players.some((player, slot) => {
          const man = frame.players[slot];
          return (
            player.on_pitch !== man.on_pitch ||
            (man.on_pitch && (player.x !== man.x || player.y !== man.y))
          );
        })
      );
    });
    expect(different).toBe(-1);
  }, 120_000);
});
