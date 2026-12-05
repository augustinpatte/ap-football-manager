import { invoke } from "@tauri-apps/api/core";

import type { GameStateData } from "../store/gameStore";
import type { NegotiationPolicy } from "../store/types";

/** Why a senior place is promised to somebody who is not on the list today. */
export type PlaceReason = "loanReturn" | "pendingTransfer" | "pendingLoan";

export interface PlaceCommitment {
  player_id: string;
  player_name: string;
  reason: PlaceReason;
  /** The borrower for a loan return; the selling or lending club for an arrival. */
  other_club: string;
  date: string | null;
}

export interface ListedPlayer {
  player_id: string;
  player_name: string;
}

/** The senior list place by place, as the registration gate counts it. */
export interface SeniorPlaces {
  limit: number;
  registered: number;
  loaned_in: number;
  held: PlaceCommitment[];
  given_up: PlaceCommitment[];
  unregistered: ListedPlayer[];
  youth: number;
  usable: number;
}

export type PositionGroup = "Goalkeeper" | "Defender" | "Midfielder" | "Forward";

export type RecruitmentBlocker =
  | "notDelegated"
  | "noAssistant"
  | "windowClosed"
  | "noPlace"
  | "noTransferMoney"
  | "noWageRoom";

export interface SearchSummary {
  date: string;
  weighed: number;
  overpriced: number;
  unaffordable: number;
  unwilling: number;
  not_possible: number;
}

export interface RecruitmentStatus {
  delegated: boolean;
  asksFirst: boolean;
  preferredSize: number;
  plannedSize: number;
  usablePlaces: number;
  transferMoney: number;
  wageRoom: number;
  groups: { group: PositionGroup; have: number; want: number; urgent: boolean }[];
  priorities: { group: PositionGroup; kind: "urgent" | "depth" | "quality" }[];
  talks: { playerId: string; playerName: string; group: PositionGroup }[];
  blockers: RecruitmentBlocker[];
  windowOpensOn: string | null;
  lastSearch: SearchSummary | null;
}

/** The senior list place by place; `null` when the backend has nothing to say. */
export async function getSeniorPlaces(): Promise<SeniorPlaces | null> {
  const answer = await invoke<SeniorPlaces | null>("get_senior_places");
  return Array.isArray(answer?.held) ? answer : null;
}

/** Why the staff is or is not recruiting; `null` when the backend has nothing to say. */
export async function getRecruitmentStatus(): Promise<RecruitmentStatus | null> {
  const answer = await invoke<RecruitmentStatus | null>("get_recruitment_status");
  return Array.isArray(answer?.groups) ? answer : null;
}

export async function setLoanReturnPlace(playerId: string, held: boolean): Promise<GameStateData> {
  return invoke<GameStateData>("set_loan_return_place", { playerId, held });
}

export async function setNegotiationPolicy(policy: NegotiationPolicy): Promise<GameStateData> {
  return invoke<GameStateData>("set_negotiation_policy", { policy });
}
