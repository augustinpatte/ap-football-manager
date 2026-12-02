import type { CommandArgs, CommandHandlers } from "./harnessIpc";

/**
 * What the mocked backend is doing, from `?state=` on the page URL: the screen's populated state
 * (the default), the answers a brand-new career gives (`empty`), a backend that has not answered
 * yet (`loading`), reads that fail (`failed`) and actions that fail (`actionFailed`).
 */
export const HARNESS_STATES = ["populated", "empty", "loading", "failed", "actionFailed"] as const;
export type HarnessState = (typeof HARNESS_STATES)[number];

export function readHarnessState(search: string): HarnessState {
  const state = new URLSearchParams(search).get("state");
  return HARNESS_STATES.find((known) => known === state) ?? "populated";
}

/** A command that only reads: the app names these `get_…`, `list_…` and `search_…`. */
export function isRead(command: string): boolean {
  return /^(get|list|search)_/.test(command);
}

/**
 * The shape of `value` with nothing in it: lists are empty, numbers zero, text blank, flags false,
 * and `null` stays `null`. It keeps every key, so a screen reads an empty answer of the shape it
 * expects and not a missing one.
 */
export function emptyOf(value: unknown): unknown {
  if (Array.isArray(value)) return [];
  if (value === null || value === undefined) return value;
  if (typeof value === "number") return 0;
  if (typeof value === "string") return "";
  if (typeof value === "boolean") return false;
  if (typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value as Record<string, unknown>).map(([key, child]) => [key, emptyOf(child)]),
    );
  }
  return value;
}

/** The commands whose answer is the app's own state and not a screen's data: left as they are. */
const SHELL_COMMANDS = new Set([
  "get_settings",
  "get_active_game",
  "get_active_save_id",
  "get_career_stage",
  "get_rating_tiers",
]);

const NEVER = new Promise<never>(() => {});

/** `handlers` as a backend in `state` would answer them. The populated state is `handlers` itself. */
export function handlersForState(handlers: CommandHandlers, state: HarnessState): CommandHandlers {
  if (state === "populated") return handlers;
  return Object.fromEntries(
    Object.entries(handlers).map(([command, handler]) => [
      command,
      (args: CommandArgs): unknown => {
        if (SHELL_COMMANDS.has(command)) return handler(args);
        if (state === "actionFailed") {
          if (isRead(command)) return handler(args);
          throw new Error(`page harness: ${command} failed`);
        }
        if (!isRead(command)) return handler(args);
        if (state === "loading") return NEVER;
        if (state === "failed") {
          return Promise.reject(new Error(`page harness: ${command} could not be read`));
        }
        const answer = handler(args);
        return answer instanceof Promise ? answer.then(emptyOf) : emptyOf(answer);
      },
    ]),
  );
}
