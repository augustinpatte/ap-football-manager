import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

import { showError } from "../../lib/errorDialog";
import { onAutoSaveFailed } from "../../services/sessionService";
import { resolveBackendKeyError } from "../../utils/backendI18n";

/**
 * Says so when Auto-Save could not write the career. The day that was just played stands in memory;
 * until a save succeeds the file is a day behind, and a player who believed Auto-Save was on would
 * otherwise find that out by losing it. Renders nothing.
 */
export default function AutoSaveFailureNotice(): null {
  const { t } = useTranslation();
  const tRef = useRef(t);
  tRef.current = t;

  useEffect(() => {
    if (!isTauri()) return;
    let release: (() => void) | undefined;
    let disposed = false;
    void onAutoSaveFailed((reasonKey) => {
      const translate = tRef.current;
      const reason = resolveBackendKeyError(reasonKey, "");
      void showError(
        translate("autoSaveFailure.title"),
        translate("autoSaveFailure.message", { reason }).replace(/\s+/g, " ").trim(),
      );
    })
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

  return null;
}
