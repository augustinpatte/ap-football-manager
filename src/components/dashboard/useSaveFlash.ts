import { useCallback, useEffect, useRef, useState } from "react";

/** How long the SAVE button says "Saved" after a save. */
export const SAVE_FLASH_MS = 2000;

/**
 * The "Saved" state of the SAVE button, for a manual and an automatic save alike. One timer is
 * owned here: a second save while the first is showing restarts the two seconds instead of letting
 * the first timer cut the second short, and the timer is cancelled when the dashboard goes away or
 * the career on screen changes, so a save of one career never shows on another.
 */
export function useSaveFlash(careerToken: number | undefined): {
  saveFlash: boolean;
  showSaved: () => void;
  hideSaved: () => void;
} {
  const [saveFlash, setSaveFlash] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const clear = useCallback(() => {
    if (timer.current !== null) {
      clearTimeout(timer.current);
      timer.current = null;
    }
  }, []);

  const hideSaved = useCallback(() => {
    clear();
    setSaveFlash(false);
  }, [clear]);

  const showSaved = useCallback(() => {
    clear();
    setSaveFlash(true);
    timer.current = setTimeout(() => {
      timer.current = null;
      setSaveFlash(false);
    }, SAVE_FLASH_MS);
  }, [clear]);

  useEffect(() => {
    hideSaved();
    return clear;
  }, [careerToken, hideSaved, clear]);

  return { saveFlash, showSaved, hideSaved };
}
