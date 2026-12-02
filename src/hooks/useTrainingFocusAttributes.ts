import { useEffect, useState } from "react";

import { getTrainingFocusAttributes } from "../services/trainingService";
import type { TrainingFocusAttributesData } from "../store/types";
import type { RefreshFailure } from "./useRefreshFailure";

export function useTrainingFocusAttributes(
  refresh?: RefreshFailure,
): Record<string, TrainingFocusAttributesData> {
  const [byFocus, setByFocus] = useState<Record<string, TrainingFocusAttributesData>>({});
  const reportFailure = refresh?.reportFailure;
  const reportSuccess = refresh?.reportSuccess;
  const attempt = refresh?.attempt;

  useEffect(() => {
    let cancelled = false;
    getTrainingFocusAttributes()
      .then((entries) => {
        if (cancelled) return;
        setByFocus(Object.fromEntries(entries.map((entry) => [entry.focus, entry])));
        reportSuccess?.("focusAttributes");
      })
      .catch((error) => {
        console.error("Failed to load training focus attributes:", error);
        if (!cancelled) reportFailure?.("focusAttributes", error);
      });
    return () => {
      cancelled = true;
    };
  }, [attempt, reportFailure, reportSuccess]);

  return byFocus;
}
