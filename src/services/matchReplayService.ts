import { invoke } from "@tauri-apps/api/core";

export interface StoredReplayResponse {
  replay_json: string;
}

export interface SpatialMatchResponse<TGame, TEvent> {
  game: TGame;
  home_goals: number;
  away_goals: number;
  events: TEvent[];
  /** The home side's share of the ball in per cent, from the engine's report. */
  home_possession: number;
}

export function simulateSpatialMatch<TGame, TEvent>(): Promise<
  SpatialMatchResponse<TGame, TEvent>
> {
  return invoke<SpatialMatchResponse<TGame, TEvent>>("simulate_spatial_match");
}

export function prepareSpatialReplay(): Promise<StoredReplayResponse> {
  return invoke<StoredReplayResponse>("prepare_spatial_replay");
}

export function finishSpatialReplay<TGame, TEvent>(): Promise<SpatialMatchResponse<TGame, TEvent>> {
  return invoke<SpatialMatchResponse<TGame, TEvent>>("finish_spatial_replay");
}

/** Reads the persisted document only; the backend deliberately never simulates here. */
export function loadMatchReplay(
  competitionId: string,
  fixtureId: string,
): Promise<StoredReplayResponse | null> {
  return invoke<StoredReplayResponse | null>("load_spatial_replay", { competitionId, fixtureId });
}

export interface StoredReplaySummary {
  competition_id: string;
  fixture_id: string;
  /** Still watchable; otherwise it was dropped for more recent ones. */
  kept: boolean;
}

export interface ReplayAvailability {
  /** How many recordings a career keeps. */
  limit: number;
  replays: StoredReplaySummary[];
}

/** Which matches have, or had, a recording: one read for a whole calendar, no document loaded. */
export function listMatchReplays(): Promise<ReplayAvailability> {
  return invoke<ReplayAvailability>("list_match_replays");
}
