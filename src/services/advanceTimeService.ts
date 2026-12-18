import { invoke } from "@tauri-apps/api/core";

import type { GameStateData } from "../store/gameStore";

export interface BlockerData {
  id: string;
  severity: string;
  text: string;
  text_key?: string;
  text_params?: Record<string, string>;
  tab: string;
}

/** One finished match shown in the post-advance results recap. */
export interface AdvanceMatchResultData {
  date: string;
  competition: string;
  international: boolean;
  home_team: string;
  away_team: string;
  home_goals: number;
  away_goals: number;
  home_penalties?: number | null;
  away_penalties?: number | null;
  involves_user: boolean;
}

export interface AdvanceTimeWithModeResponse {
  action: string;
  game?: GameStateData;
  snapshot?: unknown;
  fixture_index?: number;
  competition_id?: string;
  fixture_id?: string;
  mode?: string;
  round_summary?: unknown;
  cup_round_summaries?: unknown;
  results?: AdvanceMatchResultData[];
  /** Set when `action` is "blocked": what stopped the day, which was not played. */
  blockers?: BlockerData[];
}

export interface SkipToMatchDayResponse {
  /**
   * What ended the run: "arrived" (a match is today), "day_limit" (60 days passed with no match),
   * "season_complete" (the user's season is over), "blocked" or "fired".
   */
  action: string;
  game?: GameStateData;
  blockers?: BlockerData[];
  days_skipped?: number;
  results?: AdvanceMatchResultData[];
}

/**
 * `ignoreBlockers` is the manager's explicit "Continue anyway": without it the backend stops on a
 * standing blocker and answers `blocked` instead of playing the day.
 */
export async function advanceTimeWithMode(
  mode: string,
  ignoreBlockers = false,
): Promise<AdvanceTimeWithModeResponse> {
  return ignoreBlockers
    ? invoke<AdvanceTimeWithModeResponse>("advance_time_with_mode", {
        mode,
        ignoreBlockers: true,
      })
    : invoke<AdvanceTimeWithModeResponse>("advance_time_with_mode", { mode });
}

/**
 * The blockers standing now. A check that cannot be answered rejects: it must never look like
 * "nothing is blocking", or an unresolved decision would be played past because a request failed.
 */
export async function checkBlockingActions(logContext: string): Promise<BlockerData[]> {
  try {
    const blockers = await invoke<BlockerData[]>("check_blocking_actions");
    console.info(`[useAdvanceTime] ${logContext}:blockers`, {
      count: blockers.length,
      blockers,
    });
    return blockers;
  } catch (err) {
    console.warn(`[useAdvanceTime] ${logContext}:blockerCheckFailed`, err);
    throw err;
  }
}

export async function skipToMatchDay(ignoreBlockers = false): Promise<SkipToMatchDayResponse> {
  return ignoreBlockers
    ? invoke<SkipToMatchDayResponse>("skip_to_match_day", { ignoreBlockers: true })
    : invoke<SkipToMatchDayResponse>("skip_to_match_day");
}

/** Per-day response used by the digest feed loop. */
export interface OneDayResponse {
  /** "advanced" | "match_day" | "season_complete" | "blocked" | "fired" */
  action: string;
  game?: GameStateData;
  /** YYYY-MM-DD of the day that was checked or processed. */
  date: string;
  results?: AdvanceMatchResultData[];
  blockers?: BlockerData[];
}

/**
 * Advance exactly one day. Stop conditions (match today, blocker) are checked
 * *before* advancing so the frontend digest loop can surface per-day events
 * without ever auto-simulating the user's own match.
 */
export async function advanceOneDay(ignoreBlockers = false): Promise<OneDayResponse> {
  // `ignoreBlockers` is the manager's "continue anyway": today is played whatever blocks it.
  return ignoreBlockers
    ? invoke<OneDayResponse>("advance_one_day", { ignoreBlockers: true })
    : invoke<OneDayResponse>("advance_one_day");
}

/**
 * The manager chose to carry on past the contract warnings showing: they are dealt with until
 * the player's contract reaches its next stage, instead of being raised again every day.
 */
export async function acknowledgeContractWarnings(): Promise<number> {
  return invoke<number>("acknowledge_contract_warnings");
}
