import { useCallback, useEffect, useRef, useState } from "react";

import type { SavedStamp } from "../../services/sessionService";
import { fileHoldsShown } from "../../store/gameSnapshotOrder";

/** How long the SAVE button says "Saved" after a save. */
export const SAVE_FLASH_MS = 2000;

/** What is on screen, as far as a save can cover it. */
export interface ShownCareer {
  career_token?: number;
  state_revision?: number;
  /** Inbox edits made in this window: they carry no revision (`gameStore.messageEditSeq`). */
  messageEdits?: number;
}

/**
 * The "Saved" state of the SAVE button, for a manual and an automatic save alike. It is true for
 * two seconds and only while the file holds what is on screen: a day played or a letter answered
 * inside those two seconds is not saved, and the button must not say it is. One timer is owned
 * here: a second save while the first is showing restarts the two seconds, and the timer is
 * cancelled when the dashboard goes away or the career on screen changes.
 */
export function useSaveFlash(shown: ShownCareer): {
  saveFlash: boolean;
  /** `stamp` is what the file holds; without one it holds the screen as it is now. */
  showSaved: (stamp?: SavedStamp) => void;
  hideSaved: () => void;
} {
  const [saved, setSaved] = useState<ShownCareer | null>(null);
  const shownNow = useRef(shown);
  shownNow.current = shown;
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const clear = useCallback(() => {
    if (timer.current !== null) {
      clearTimeout(timer.current);
      timer.current = null;
    }
  }, []);

  const hideSaved = useCallback(() => {
    clear();
    setSaved(null);
  }, [clear]);

  const showSaved = useCallback(
    (stamp?: SavedStamp) => {
      clear();
      setSaved({ ...shownNow.current, ...stamp });
      timer.current = setTimeout(() => {
        timer.current = null;
        setSaved(null);
      }, SAVE_FLASH_MS);
    },
    [clear],
  );

  useEffect(() => {
    hideSaved();
    return clear;
  }, [shown.career_token, hideSaved, clear]);

  const saveFlash =
    saved !== null &&
    saved.messageEdits === shown.messageEdits &&
    fileHoldsShown(shown, {
      career_token: saved.career_token ?? Number.NaN,
      state_revision: saved.state_revision ?? Number.POSITIVE_INFINITY,
    });
  return { saveFlash, showSaved, hideSaved };
}
