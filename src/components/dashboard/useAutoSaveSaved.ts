import { isTauri } from "@tauri-apps/api/core";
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
    if (!isTauri()) return;
    let release: (() => void) | undefined;
    let disposed = false;
    void onAutoSaved(() => latest.current())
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
