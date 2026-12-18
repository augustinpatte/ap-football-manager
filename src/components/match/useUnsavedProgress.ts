import { useCallback, useState } from "react";

/**
 * What a live match knows about progress the saved career does not have yet: true once the engine
 * has moved or taken an order since the career was last saved. It only decides whether the screen
 * may keep saying "saved". Whether the application may close is decided by the backend, which
 * compares the match it holds with what the file holds (see `AppCloseGuard`).
 */
export function useUnsavedProgress() {
  // A match opened from a save starts false.
  const [unsaved, setUnsaved] = useState(false);

  return {
    unsaved,
    setUnsaved,
    markSaved: useCallback(() => setUnsaved(false), []),
  };
}
