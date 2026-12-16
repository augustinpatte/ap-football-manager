import { invoke } from "@tauri-apps/api/core";

import type { GameStateData } from "../store/gameStore";

/** The occasions on which the manager can speak, as the backend names them. */
export type InteractionKind =
  | "teamMeeting"
  | "preMatchTalk"
  | "halfTimeTalk"
  | "postMatchTalk"
  | "preMatchPress"
  | "postMatchPress";

/** Where a match-bound occasion is played; meetings and half-time talks name none. */
export interface InteractionTarget {
  kind: InteractionKind;
  competitionId?: string | null;
  fixtureId?: string | null;
}

/** One thing to talk about (or one question), with the authored options the manager may choose. */
export interface TopicOffer {
  id: string;
  /** A word the wording varies on (a result, a performance). */
  variant: string;
  /** Names and figures the wording quotes. */
  params: Record<string, string>;
  options: string[];
  /** The player a press question is about, chosen by the backend. */
  targetPlayerId: string | null;
}

export interface Choice {
  topic: string;
  option: string;
}

export type ReactionBand = "positive" | "neutral" | "negative";

export interface Reaction {
  player_id: string;
  player_name: string;
  band: ReactionBand;
}

export type Mood = "lifted" | "steady" | "soured";

export interface InteractionOutcome {
  key: string;
  kind: InteractionKind;
  skipped: boolean;
  alreadyHeld: boolean;
  positive: number;
  neutral: number;
  negative: number;
  mood: Mood;
  choices: Choice[];
  reactions: Reaction[];
  /** What the words reach on the pitch; `null` for no sporting effect. */
  matchEffect: "wholeMatch" | "secondHalf" | null;
}

export interface InteractionOffer {
  kind: InteractionKind;
  key: string;
  available: boolean;
  /** Why nothing can be said now; `days` is the days left of a meeting's cooldown. */
  unavailable: { key: string; days: number | null } | null;
  /** What was recorded, when the occasion has been used. */
  held: InteractionOutcome | null;
  topics: TopicOffer[];
  opponentName: string;
  score: [number, number] | null;
  audience: number;
}

export interface InteractionCommitted {
  outcome: InteractionOutcome;
  /** Whether this call changed anything: a repeated call returns the first outcome unchanged. */
  changed: boolean;
  game: GameStateData;
}

function args(target: InteractionTarget) {
  return {
    kind: target.kind,
    competitionId: target.competitionId ?? null,
    fixtureId: target.fixtureId ?? null,
  };
}

export async function getInteractionOffer(target: InteractionTarget): Promise<InteractionOffer> {
  return invoke<InteractionOffer>("get_interaction_offer", args(target));
}

/** Holds the occasion with the chosen options, or declines it (`skip`). Nothing but identifiers
 *  is sent: the effect of an option is the backend's. */
export async function commitInteraction(
  target: InteractionTarget,
  choices: Choice[],
  skip = false,
): Promise<InteractionCommitted> {
  return invoke<InteractionCommitted>("commit_interaction", { ...args(target), choices, skip });
}
