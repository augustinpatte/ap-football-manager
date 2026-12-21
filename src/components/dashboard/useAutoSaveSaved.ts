import { useEffect, useRef } from "react";

import { onAutoSaved, type SavedStamp } from "../../services/sessionService";
import { fileHoldsShown } from "../../store/gameSnapshotOrder";
import { useGameStore } from "../../store/gameStore";

/**
 * Calls `onSaved` each time the backend reports that Auto-Save wrote the career, and only when the
 * file holds everything on screen: the stamp must name the career shown and a revision the screen
 * has not passed. A save for a career the player has left, or older than a change made since, is
 * dropped; the event may arrive before the answer to the command that caused it, in which case the
 * file is ahead of the screen and the save still counts. Without this hook the only sign of a
 * working Auto-Save is the absence of an error, which is no sign at all.
 */
export function useAutoSaveSaved(onSaved: (stamp: SavedStamp) => void): void {
  const latest = useRef(onSaved);
  latest.current = onSaved;

  useEffect(() => {
    let release: (() => void) | undefined;
    let disposed = false;
    // Outside the desktop shell (a test, the browser) there is nothing to listen to: the
    // subscription is refused and the screen simply never hears of an automatic save.
    Promise.resolve()
      .then(() =>
        onAutoSaved((stamp) => {
          if (fileHoldsShown(useGameStore.getState().gameState, stamp)) latest.current(stamp);
        }),
      )
      .then((unlisten) => {
        if (disposed) unlisten();
        else release = unlisten;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      release?.();
    };
  }, []);
}
