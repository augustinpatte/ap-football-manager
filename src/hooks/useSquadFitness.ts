import { useEffect, useState } from "react";

import { getSquadFitness, type SquadFitness } from "../services/squadService";
import type { RefreshFailure } from "./useRefreshFailure";

/**
 * How fit the user's squad is, from the backend (the one summary the staff's warnings use). It asks
 * again when `revision` (the game) changes and keeps the last answer meanwhile; `null` until the
 * first answer, and after a failed one (the last answer may belong to another career).
 */
export function useSquadFitness(revision?: unknown, refresh?: RefreshFailure): SquadFitness | null {
  const [fitness, setFitness] = useState<SquadFitness | null>(null);
  const reportFailure = refresh?.reportFailure;
  const reportSuccess = refresh?.reportSuccess;
  const attempt = refresh?.attempt;

  useEffect(() => {
    let cancelled = false;
    getSquadFitness()
      .then((answer) => {
        if (cancelled) return;
        setFitness(answer);
        reportSuccess?.("fitness");
      })
      .catch((error: unknown) => {
        console.error("Failed to read the squad fitness:", error);
        if (cancelled) return;
        setFitness(null);
        reportFailure?.("fitness", error);
      });
    return () => {
      cancelled = true;
    };
  }, [revision, attempt, reportFailure, reportSuccess]);

  return fitness;
}
