import { useEffect, useState } from "react";

import { getTrainingOutlook, type TrainingOutlookData } from "../services/trainingService";
import type { RefreshFailure } from "./useRefreshFailure";

/**
 * What the club's training will really do, from the backend (taper, fixtures, coaching). It asks
 * again when `revision` (the game) changes and keeps the last answer meanwhile; `null` until the
 * first answer and after a failed one.
 */
export function useTrainingOutlook(
  revision?: unknown,
  refresh?: RefreshFailure,
): TrainingOutlookData | null {
  const [outlook, setOutlook] = useState<TrainingOutlookData | null>(null);
  const reportFailure = refresh?.reportFailure;
  const reportSuccess = refresh?.reportSuccess;
  const attempt = refresh?.attempt;

  useEffect(() => {
    let cancelled = false;
    getTrainingOutlook()
      .then((answer) => {
        if (cancelled) return;
        setOutlook(answer ?? null);
        reportSuccess?.("outlook");
      })
      .catch((error: unknown) => {
        console.error("Failed to read the training outlook:", error);
        if (cancelled) return;
        setOutlook(null);
        reportFailure?.("outlook", error);
      });
    return () => {
      cancelled = true;
    };
  }, [revision, attempt, reportFailure, reportSuccess]);

  return outlook;
}
