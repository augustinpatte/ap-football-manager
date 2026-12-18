import { useState, useRef, useEffect } from "react";

import { useGameStore } from "../store/gameStore";
import type { GameStateData } from "../store/gameStore";
import type { BlockerData, OneDayResponse } from "../services/advanceTimeService";
import { advanceOneDay } from "../services/advanceTimeService";
import { getActiveGame } from "../services/sessionService";
import { buildAdvanceRecap, detectAttentionEvents } from "../components/dashboard/advanceRecap";
import type { AttentionEventKind, DigestEntry } from "../components/dashboard/advanceRecap";

export type { DigestEntry } from "../components/dashboard/advanceRecap";

export type DigestStopReason =
  | { kind: "match_day" }
  /** The run used its days with no match for the club; nothing was played on the user's behalf. */
  | { kind: "day_limit"; days: number }
  /** The user's season is over: the rollover is theirs to start. */
  | { kind: "season_complete" }
  | { kind: "blocked"; blockers: BlockerData[] }
  | { kind: "event"; events: AttentionEventKind[] }
  | { kind: "fired" }
  | { kind: "stopped" }
  | { kind: "error" };

const MAX_DIGEST_DAYS = 60;

type DayOutcome = "advanced" | "fired" | "match_day" | "season_complete" | "blocked" | "invalid";

/**
 * Puts what `advance_one_day` answered on screen and names what it was. A day that was played
 * (`advanced`, `fired`) always carries its snapshot; a day that was not (`match_day`,
 * `season_complete`, `blocked`)
 * carries the unchanged game, applied only when it differs from the one shown, so asking again
 * does not mark a saved career as changed. An answer that is neither (a played day with no game,
 * an action this client does not know) is `invalid`.
 */
function settleDay(
  result: OneDayResponse,
  setGameState: (state: GameStateData) => void,
): DayOutcome {
  const game = result.game as GameStateData | undefined;
  switch (result.action) {
    case "advanced":
    case "fired":
      if (!game) return "invalid";
      setGameState(game);
      return result.action;
    case "match_day":
    case "season_complete":
    case "blocked":
      if (game && differsFromShown(game)) setGameState(game);
      return result.action;
    default:
      return "invalid";
  }
}

function differsFromShown(game: GameStateData): boolean {
  const shown = useGameStore.getState().gameState;
  return (
    !shown ||
    shown.career_token !== game.career_token ||
    shown.state_revision !== game.state_revision
  );
}

/** Best effort: the store's own fences drop whatever is older than what is already shown. */
async function reconcileWithBackend(setGameState: (state: GameStateData) => void): Promise<void> {
  try {
    setGameState(await getActiveGame());
  } catch (err) {
    console.warn("[useDigestAdvance] could not refresh the game after a failed day:", err);
  }
}

export function useDigestAdvance(
  setGameState: (state: GameStateData) => void,
  onFired: () => void,
) {
  const [isRunning, setIsRunning] = useState(false);
  const [isAborting, setIsAborting] = useState(false);
  const [entries, setEntries] = useState<DigestEntry[]>([]);
  const [stopReason, setStopReason] = useState<DigestStopReason | null>(null);
  // Stop means "do not dispatch another day". It never un-plays a day the backend already
  // committed: that day's snapshot is applied whatever the flag says.
  const abortRef = useRef(false);
  const inFlightRef = useRef(false);

  // Leaving the screen stops the loop at its next day boundary; an answer already on its way is
  // still applied through the store, which fences stale and closed-career snapshots itself.
  useEffect(
    () => () => {
      abortRef.current = true;
    },
    [],
  );

  const startDigest = async (options?: { resume?: boolean; ignoreBlockers?: boolean }) => {
    if (inFlightRef.current) return;
    inFlightRef.current = true;
    abortRef.current = false;
    setIsRunning(true);
    setIsAborting(false);
    // Resuming (e.g. after an attention-event pause) keeps the feed so the
    // digest reads as one continuous run.
    if (!options?.resume) setEntries([]);
    setStopReason(null);

    // The career this run was started in. Everything that talks to the player (feed, stop reason,
    // dismissal modal) and every further day belongs to it alone.
    const startedInCareer = useGameStore.getState().careerEpoch;
    const inStartedCareer = () => useGameStore.getState().careerEpoch === startedInCareer;

    let daysProcessed = 0;
    // "Continue anyway" covers the blockers it was given for, i.e. the first day; the next
    // day's blockers are asked about again.
    let ignoreBlockers = options?.ignoreBlockers ?? false;

    try {
      while (daysProcessed < MAX_DIGEST_DAYS) {
        if (!inStartedCareer()) return;
        if (abortRef.current) {
          setStopReason({ kind: "stopped" });
          return;
        }

        const result = await advanceOneDay(ignoreBlockers);
        ignoreBlockers = false;

        const outcome = settleDay(result, setGameState);
        if (!inStartedCareer()) return;

        if (outcome === "invalid") {
          // The command broke its contract: the backend may have played a day we were not told
          // about. Show what it holds now and stop, instead of asking for more days.
          await reconcileWithBackend(setGameState);
          setStopReason({ kind: "error" });
          return;
        }
        if (outcome === "fired") {
          setStopReason({ kind: "fired" });
          onFired();
          return;
        }
        if (outcome === "match_day") {
          setStopReason({ kind: "match_day" });
          return;
        }
        if (outcome === "season_complete") {
          setStopReason({ kind: "season_complete" });
          return;
        }
        if (outcome === "blocked") {
          setStopReason({ kind: "blocked", blockers: result.blockers ?? [] });
          return;
        }

        // outcome === "advanced": the day happened, so it is recorded even if Stop was pressed.
        const game = result.game as GameStateData;
        const recap = buildAdvanceRecap(game, result.date, result.results ?? []);
        setEntries((prev) => [...prev, { date: result.date, recap }]);
        daysProcessed++;
        const events = detectAttentionEvents(game, recap);
        if (events.length > 0) {
          setStopReason({ kind: "event", events });
          return;
        }
      }
      // The run used its days and reached nothing: say so rather than end silently.
      setStopReason({ kind: "day_limit", days: daysProcessed });
    } catch (err) {
      console.error("[useDigestAdvance] error during digest loop:", err);
      // A rejected call may still have played its day; the screen must not stay on the old one.
      if (inStartedCareer()) {
        await reconcileWithBackend(setGameState);
        setStopReason({ kind: "error" });
      }
    } finally {
      inFlightRef.current = false;
      setIsRunning(false);
      setIsAborting(false);
    }
  };

  // Present an already-completed batch advance (Skip to Match Day, plain
  // Continue) in the same digest feed the streaming loop fills, so every
  // advance flow shares one UI.
  const showStaticDigest = (staticEntries: DigestEntry[], reason: DigestStopReason | null) => {
    if (inFlightRef.current) return;
    setEntries(staticEntries);
    setStopReason(reason);
  };

  const abortDigest = () => {
    abortRef.current = true;
    setIsAborting(true);
  };

  const dismissDigest = () => {
    setEntries([]);
    setStopReason(null);
  };

  const isVisible = isRunning || entries.length > 0 || stopReason !== null;

  return {
    isRunning,
    isAborting,
    entries,
    stopReason,
    isVisible,
    startDigest,
    showStaticDigest,
    abortDigest,
    dismissDigest,
  };
}
