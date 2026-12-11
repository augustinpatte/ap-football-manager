import { invoke } from "@tauri-apps/api/core";

/** Where a timeline entry comes from: seen by the game in this career, or read from its records. */
export type TimelineSource = "milestone" | "archive";

export interface TimelineEntry {
  key: string;
  source: TimelineSource;
  /** A milestone kind (`firstGoal`) or an archive fact (`transfer`, `loan`, `loanEnd`, `returnToClub`). */
  kind: string;
  date: string;
  season: number;
  /** `day`: the day it happened. `observed`: the day the game saw it, which can be later. */
  precision: "day" | "observed";
  clubId: string;
  competitionId: string;
  fixtureId: string;
  /** The figure the entry is about (goals, appearances, days out, a fee in thousands). */
  value: number;
  /** A name the sentence quotes: an injury, an award, the club a player came from. */
  detail: string;
}

export interface PlayerTimeline {
  playerId: string;
  /** The day the game began to watch; empty if it has not. Nothing observed is older than this. */
  trackingSince: string;
  /** Whether the game follows this player. One it does not has only what its records state. */
  followed: boolean;
  retired: boolean;
  /**
   * Whether a movement ledger was there to read his moves from. When it was not (an archive record
   * that kept none) the absence of a move means nothing: unknown is not "never moved".
   */
  movementsKnown: boolean;
  entries: TimelineEntry[];
}

/** An answer that is not the shape the backend sends is no answer, rather than a crash. */
function isTimeline(value: unknown): value is PlayerTimeline {
  return (
    typeof value === "object" && value !== null && Array.isArray((value as PlayerTimeline).entries)
  );
}

export async function getPlayerTimeline(playerId: string): Promise<PlayerTimeline | null> {
  const answer = await invoke<unknown>("get_player_timeline", { playerId });
  return isTimeline(answer) ? answer : null;
}
