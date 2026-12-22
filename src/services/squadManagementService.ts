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

/** The senior list read for one signing, before an offer: the gate's own count, for this player. */
export interface SigningPlace {
  limit: number;
  registered: number;
  /** Places promised to other players; this deal's own is not among them. */
  held: number;
  loan_returns: number;
  pending_transfers: number;
  pending_loans: number;
  usable: number;
  own_place_held: boolean;
  already_at_club: boolean;
  /** 0 when the gate would let him in today. */
  places_to_free: number;
  registers_on: string | null;
  /** The day departures already agreed leave him a place; null when none is known. */
  place_known_on: string | null;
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
  /** An upgrade whose gain does not repay its price. */
  not_worth_it: number;
  /** Players read and rejected because none would clearly improve the side. */
  no_better_player: number;
  looked_for_upgrades: boolean;
  upgrade_waits_for_place: boolean;
  /** Why a better player was not turned into an exchange: noExpendable, windowClosed, … or "". */
  exchange_blocker?: string;
}

/** A better player the assistant means to buy once the player who makes room has gone. */
export interface ExchangeStatus {
  targetName: string;
  outgoingName: string;
  stage: "makingRoom" | "buying";
  /** What the plan waits for: the manager's yes, the manager's own listing, a buyer, or nothing. */
  waitingFor: "awaitingApproval" | "needsManager" | "waitingForBuyer" | "";
  expires: string;
  gain: number;
}

export type BuyingStance = "economical" | "balanced" | "ambitious";
export type SellingStance = "flexible" | "balanced" | "firm" | "veryFirm";

/** What the recruitment duty is doing now; one of these is always true. */
export type RecruitmentPhase =
  | "notDelegated"
  | "awaitingApproval"
  | "negotiating"
  | "registration"
  | "windowClosed"
  | "waitingForPlace"
  | "healthy"
  | "noBetterPlayer"
  | "noSuitableCandidate"
  | "searching";

export interface RecruitmentStatus {
  buying: BuyingStance;
  selling: SellingStance;
  phase: RecruitmentPhase;
  approvalsWaiting: number;
  offersWaiting: number;
  delegated: boolean;
  asksFirst: boolean;
  preferredSize: number;
  plannedSize: number;
  usablePlaces: number;
  transferMoney: number;
  wageRoom: number;
  groups: { group: PositionGroup; have: number; want: number; urgent: boolean }[];
  priorities: { group: PositionGroup; kind: "urgent" | "depth" | "quality" | "upgrade" }[];
  talks: { playerId: string; playerName: string; group: PositionGroup }[];
  blockers: RecruitmentBlocker[];
  windowOpensOn: string | null;
  lastSearch: SearchSummary | null;
  exchange?: ExchangeStatus | null;
}

/** The senior list place by place; `null` when the backend has nothing to say. */
export async function getSeniorPlaces(): Promise<SeniorPlaces | null> {
  const answer = await invoke<SeniorPlaces | null>("get_senior_places");
  return Array.isArray(answer?.held) ? answer : null;
}

/** The senior list read for signing this player; `null` when the backend has nothing to say. */
export async function getSigningPlace(playerId: string): Promise<SigningPlace | null> {
  const answer = await invoke<SigningPlace | null>("get_signing_place", { playerId });
  return typeof answer?.places_to_free === "number" ? answer : null;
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
