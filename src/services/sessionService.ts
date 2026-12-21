import type {
  GameStateData,
  BoardObjective,
  FixtureData,
  ManagerData,
  ScoutingAssignment,
  SeasonContextData,
  StandingData,
  TeamData,
  YouthScoutingAssignment,
} from "../store/types";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export function getActiveGame(): Promise<GameStateData> {
  return invoke("get_active_game");
}

export function getActiveSaveId(): Promise<string | null> {
  return invoke("get_active_save_id");
}

/** The career and state revision a save wrote: what the file holds, not what the screen shows. */
export interface SavedStamp {
  career_token: number;
  state_revision: number;
}

export function saveGame(): Promise<SavedStamp> {
  return invoke("save_game");
}

export function exitToMenu(): Promise<void> {
  return invoke("exit_to_menu");
}

/** How the application is to be closed; the backend decides what that may cost (see `closeSession`). */
export type CloseRequest = "ifSaved" | "save" | "discard";

/**
 * `closed`: the career is gone from the backend, so a late write cannot land in it and the window
 * may be destroyed. `needsDecision`: the file does not hold the latest state; the career is still
 * open and the player must choose.
 */
export type CloseOutcome = "closed" | "needsDecision";

/**
 * The one way the window or the application leaves a career. The backend compares the live state
 * with what the file holds under its own locks, so this never trusts what the screen believes is
 * saved. A refused save rejects with a translation key and leaves the career open.
 */
export function closeSession(request: CloseRequest): Promise<CloseOutcome> {
  return invoke("close_session", { request });
}

/** Sets the label of the application menu's Quit item, which the backend guards, in the player's language. */
export function setQuitMenuText(text: string): Promise<void> {
  return invoke("set_quit_menu_text", { text });
}

/** Emitted by the backend when a window close or a quit arrives over state the file does not hold. */
export const CLOSE_DECISION_EVENT = "close-needs-decision";

/** Subscribes to [`CLOSE_DECISION_EVENT`]; resolves to the function that stops listening. */
export function onCloseDecisionNeeded(handler: () => void): Promise<() => void> {
  return listen(CLOSE_DECISION_EVENT, handler);
}

/** Standing row with team name already resolved by the backend. */
export interface StandingRow extends StandingData {
  team_name: string;
}

/** Slim view of the manager's primary competition. */
export interface UserCompetitionSummary {
  competition_id: string;
  competition_name: string;
  name_key: string | null;
  standings: StandingRow[];
  upcoming_fixtures: FixtureData[];
  recent_fixtures: FixtureData[];
}

/**
 * KB-sized session payload returned by `get_session_state` and (in Phase 2)
 * by every hot command (advance_time, squad mutations, etc.).
 *
 * Contains only what the Home screen and header need — no players array,
 * no news bodies, no transfer history. Heavy collections live in slice commands.
 */
export interface SessionState {
  clock: {
    current_date: string;
    start_date: string;
  };
  manager: ManagerData;
  team: TeamData | null;
  season_context: SeasonContextData;
  board_objectives: BoardObjective[];
  scouting_assignments: ScoutingAssignment[];
  youth_scouting_assignments: YouthScoutingAssignment[];
  active_competition_ids: string[];
  unread_news_count: number;
  unread_messages_count: number;
  user_competition: UserCompetitionSummary | null;
}

/** Emitted by the backend when Auto-Save could not write the career; the payload is a translation key. */
export const AUTOSAVE_FAILED_EVENT = "autosave-failed";

/** Emitted by the backend when Auto-Save has written the career after a completed day. */
export const AUTOSAVE_SAVED_EVENT = "autosave-saved";

/**
 * Subscribes to [`AUTOSAVE_SAVED_EVENT`]; resolves to the function that stops listening. The handler
 * receives the stamp of what the file now holds, so it can tell a save that covers the screen from
 * one for another career or an older state. A payload that is not a stamp is dropped, not guessed at.
 */
export function onAutoSaved(handler: (stamp: SavedStamp) => void): Promise<() => void> {
  return listen<SavedStamp>(AUTOSAVE_SAVED_EVENT, (event) => {
    const stamp = event.payload;
    if (
      stamp &&
      typeof stamp.career_token === "number" &&
      typeof stamp.state_revision === "number"
    ) {
      handler(stamp);
    }
  });
}

/** Subscribes to [`AUTOSAVE_FAILED_EVENT`]; resolves to the function that stops listening. */
export function onAutoSaveFailed(handler: (reasonKey: string) => void): Promise<() => void> {
  return listen<string>(AUTOSAVE_FAILED_EVENT, (event) => handler(String(event.payload)));
}
