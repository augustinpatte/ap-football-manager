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
  | "cohesionChanged";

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
}

export interface DynamicsEvent {
  date: string;
  kind: DynamicsEventKind;
  playerId: string | null;
  playerName: string | null;
  band: Band | null;
}

export interface DressingRoom {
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
  events: DynamicsEvent[];
}

/** The manager's own dressing room, or `null` without a club. */
export async function getDressingRoom(): Promise<DressingRoom | null> {
  return invoke<DressingRoom | null>("get_dressing_room");
}

export async function welcomeNewcomer(playerId: string): Promise<GameStateData> {
  return invoke<GameStateData>("welcome_newcomer", { playerId });
}
