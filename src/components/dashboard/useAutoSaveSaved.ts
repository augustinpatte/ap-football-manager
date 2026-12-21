import { useEffect, useRef } from "react";

import { onAutoSaved } from "../../services/sessionService";

/**
 * Calls `onSaved` each time the backend reports that Auto-Save wrote the career. Without it the
 * only sign of a working Auto-Save is the absence of an error, which is no sign at all.
 */
export function useAutoSaveSaved(onSaved: () => void): void {
  const latest = useRef(onSaved);
  latest.current = onSaved;

  useEffect(() => {
    let release: (() => void) | undefined;
    let disposed = false;
    // Outside the desktop shell (a test, the browser) there is nothing to listen to: the
    // subscription is refused and the screen simply never hears of an automatic save.
    Promise.resolve()
      .then(() => onAutoSaved(() => latest.current()))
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
