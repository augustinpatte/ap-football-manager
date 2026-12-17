import { existsSync, readFileSync } from "node:fs";

import type { Replay } from "./m12Replay";

/**
 * The home side's player ids of a real replay, which the document does not say (the viewer is
 * given them by the game state). In order of trust: the sidecar `<file>.sides.json` an exporter
 * writes beside it (`{ home: [...], away: [...] }`); else ids named `home-*` (the fixed fixture's
 * players); else the roster split in half when it is even, home first, and **checked against the
 * events** — a goal or card credited to a side must belong to that half — so a wrong guess fails
 * loudly instead of producing a plausible wrong story. Player ids are never assumed to carry a
 * prefix.
 */
export function homeIdsOfRealReplay(replay: Replay, file: string): Set<string> {
  return homeIdsFrom(replay, readSidecar(file));
}

/** The exporter's sidecar beside `file`, if it wrote one. */
export function readSidecar(file: string): { home: string[] } | null {
  const sidecar = `${file}.sides.json`;
  return existsSync(sidecar)
    ? (JSON.parse(readFileSync(sidecar, "utf-8")) as { home: string[] })
    : null;
}

/** The same, from an already-read sidecar (or none): the part that is logic, not files. */
export function homeIdsFrom(replay: Replay, sidecar: { home: string[] } | null): Set<string> {
  if (sidecar) {
    const home = new Set(sidecar.home.filter((id) => replay.roster.includes(id)));
    if (home.size === 0) throw new Error("the sidecar names no player of this replay");
    return home;
  }
  const prefixed = replay.roster.filter((id) => id.startsWith("home-"));
  if (prefixed.length > 0) return new Set(prefixed);
  if (replay.roster.length % 2 !== 0) {
    throw new Error("the roster cannot be split into sides without a sidecar of the home ids");
  }
  const home = new Set(replay.roster.slice(0, replay.roster.length / 2));
  for (const event of replay.events) {
    const who = event.scorer ?? event.player;
    if (!who || (event.side !== "home" && event.side !== "away") || event.own_goal) continue;
    if (home.has(who) !== (event.side === "home")) {
      throw new Error(`the half-roster split contradicts the events (${event.type} by ${who})`);
    }
  }
  return home;
}
