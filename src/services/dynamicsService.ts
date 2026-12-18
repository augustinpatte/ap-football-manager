import { invoke } from "@tauri-apps/api/core";

import type { GameStateData } from "../store/gameStore";

export type Band = "low" | "middle" | "high";
export type Tier = "leader" | "influential" | "established" | "newcomer";
export type InfluenceFactor =
  | "captain"
  | "viceCaptain"
  | "leadership"
  | "teamwork"
  | "longService"
  | "regular"
  | "experienced"
  | "newArrival";
export type Outlook = "lifted" | "steady" | "flat";
export type DynamicsEventKind =
  | "arrived"
  | "captainNamed"
  | "concernRaised"
  | "concernSettled"
  | "welcomed"
  | "moodChanged"
  | "cohesionChanged"
  | "leaderLeft"
  | "concernAnswered";

/** What the manager may say to an influential player about a serious concern. */
export type ConcernResponse = "listen" | "explain" | "discuss" | "decline";

export interface RoomMember {
  playerId: string;
  name: string;
  tier: Tier;
  factors: InfluenceFactor[];
  morale: Band;
  outlook: Outlook;
}

export interface Partnership {
  firstId: string;
  firstName: string;
  secondId: string;
  secondName: string;
  starts: number;
  /** The first start together the record holds; null where it was not dated. */
  since: string | null;
  /** Where the two stand in the eleven the next match would field: an observation only. */
  lineup: "bothInEleven" | "oneOutside" | "bothOutside";
}

export interface Newcomer {
  playerId: string;
  name: string;
  arrivedOn: string | null;
  appearances: number;
  welcomed: boolean;
}

export interface Concern {
  playerId: string;
  name: string;
  category: "Contract" | "PlayingTime" | "Morale";
  serious: boolean;
  /** A leader or an influential player. */
  influential: boolean;
  /** What may be said now, as the backend validates it; empty when nothing may. */
  options: ConcernResponse[];
  /** The day he was last answered, if he has been. */
  answeredOn: string | null;
}

/** One answer the manager gave, with what it moved. */
export interface ConcernReply {
  date: string;
  playerId: string;
  playerName: string;
  response: ConcernResponse;
  trustBefore: number;
  trustAfter: number;
  stillUnresolved: boolean;
}

export interface DynamicsEvent {
  date: string;
  kind: DynamicsEventKind;
  playerId: string | null;
  playerName: string | null;
  band: Band | null;
}

export interface DressingRoom {
  /** The career this room was read from: an answer names it, so a delayed one cannot reach another. */
  careerToken: number;
  clubId: string;
  matchesRecorded: number;
  partialEvidence: boolean;
  mood: Band;
  cohesion: Band;
  unsettledStarters: number;
  settledStarters: number;
  members: RoomMember[];
  partnerships: Partnership[];
  newcomers: Newcomer[];
  concerns: Concern[];
  replies: ConcernReply[];
  events: DynamicsEvent[];
}

/** The manager's own dressing room, or `null` without a club. */
export async function getDressingRoom(): Promise<DressingRoom | null> {
  return invoke<DressingRoom | null>("get_dressing_room");
}

export async function welcomeNewcomer(playerId: string): Promise<GameStateData> {
  return invoke<GameStateData>("welcome_newcomer", { playerId });
}

/** What the screen showed when an answer was chosen: the backend refuses the answer if it changed. */
export interface ConcernExpectation {
  careerToken: number;
  clubId: string;
  category: Concern["category"];
}

/** Answers an influential player's serious concern; the backend checks every part of it. */
export async function respondToConcern(
  playerId: string,
  response: ConcernResponse,
  expected: ConcernExpectation,
): Promise<GameStateData> {
  return invoke<GameStateData>("respond_to_concern", { playerId, response, expected });
}
