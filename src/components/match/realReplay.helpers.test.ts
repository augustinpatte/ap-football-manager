import { describe, expect, it } from "vitest";

import type { Replay } from "./m12Replay";
import { homeIdsFrom } from "./realReplay.helpers";

const replay = (roster: string[], events: Replay["events"] = []): Replay =>
  ({ roster, events, frames: [], schema_version: 1, home_team: "h", away_team: "a" }) as Replay;

describe("homeIdsOfRealReplay", () => {
  /** Given arbitrary ids and the sidecar an exporter writes, Then the sidecar is the truth. */
  it("trusts the sidecar over any naming", () => {
    const sidecar = { home: ["u2", "u4"] };
    expect([...homeIdsFrom(replay(["u1", "u2", "u3", "u4"]), sidecar)]).toEqual(["u2", "u4"]);
  });

  /** Given the fixed fixture's `home-*` ids and no sidecar, Then they are the home side. */
  it("keeps reading the fixed fixture's prefixed ids", () => {
    const ids = homeIdsFrom(replay(["home-1", "away-1", "home-2"]), null);
    expect([...ids].sort()).toEqual(["home-1", "home-2"]);
  });

  /** Given unprefixed ids with an even roster and events that agree with a half split, Then the first half is home. */
  it("splits an even roster in half when the events agree", () => {
    const events = [{ t_ms: 1, type: "goal", side: "away", scorer: "d" }];
    const ids = homeIdsFrom(replay(["a", "b", "c", "d"], events), null);
    expect([...ids]).toEqual(["a", "b"]);
  });

  /** Given events that contradict the half split, Then it fails loudly instead of guessing. */
  it("refuses a split the events contradict", () => {
    const events = [{ t_ms: 1, type: "goal", side: "home", scorer: "d" }];
    expect(() => homeIdsFrom(replay(["a", "b", "c", "d"], events), null)).toThrow(/contradicts/);
  });

  /** Given an odd roster and nothing else to go by, Then it says so. */
  it("refuses an odd roster with no sidecar", () => {
    expect(() => homeIdsFrom(replay(["a", "b", "c"]), null)).toThrow();
  });
});
