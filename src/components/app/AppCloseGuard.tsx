import { type JSX, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";

import {
  closeSession,
  onCloseDecisionNeeded,
  type CloseRequest,
} from "../../services/sessionService";
import { resolveBackendKeyError } from "../../utils/backendI18n";
import DashboardCloseConfirmModal from "../dashboard/DashboardCloseConfirmModal";

/**
 * The single answer to "the window or the application is closing over state the file does not hold".
 *
 * The decision to ask is the backend's (it holds the career and what the file last held, and it
 * also intercepts Cmd+Q, which never reaches a window). This component only asks the player and
 * reports the choice back through `closeSession`; the window is destroyed only once the backend
 * says the career is gone, so a failed or refused save leaves the career open and says why.
 */
export default function AppCloseGuard(): JSX.Element | null {
  const { t } = useTranslation();
  const tRef = useRef(t);
  tRef.current = t;
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // A ref as well as state: a second click, or a second Cmd+Q, in the same frame starts nothing new.
  const working = useRef(false);

  useEffect(() => {
    if (!isTauri()) return;
    let release: (() => void) | undefined;
    let disposed = false;
    void onCloseDecisionNeeded(() => setAsking(true))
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

  const choose = useCallback(async (request: CloseRequest) => {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError(null);
    try {
      const outcome = await closeSession(request);
      if (outcome === "closed") {
        await getCurrentWindow().destroy();
        return;
      }
      // The file fell behind again while the player chose: ask again rather than close over it.
    } catch (failure) {
      setError(resolveBackendKeyError(failure, tRef.current("closeConfirm.failed")));
    } finally {
      working.current = false;
      setBusy(false);
    }
  }, []);

  if (!asking) return null;
  return (
    <DashboardCloseConfirmModal
      error={error}
      busy={busy}
      onCancel={() => {
        setAsking(false);
        setError(null);
      }}
      onQuitWithoutSave={() => void choose("discard")}
      onSaveAndQuit={() => void choose("save")}
    />
  );
}
