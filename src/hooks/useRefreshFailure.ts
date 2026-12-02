import { useCallback, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { describeError } from "../utils/errorMessage";

/**
 * What a screen knows about the *reads* that keep it up to date.
 *
 * A screen that keeps showing the last information it loaded when a refresh fails is showing
 * something that may be out of date. It says so through this hook and `RefreshFailedNotice`:
 * every read reports its outcome under its own `source` name, and the screen is "failed" while
 * any source still is. A later success of the same source clears it; `retry` bumps `attempt`,
 * which the reading effects list among their dependencies, so each one asks again.
 *
 * This is for failed *reads* only. A failed action (a save, a bid) is the action's own message,
 * because the two ask different things of the player: a read changes nothing and is safe to retry.
 */
export interface RefreshFailure {
  /** True while at least one read of the screen has failed and not yet succeeded. */
  failed: boolean;
  /** The code to quote when the failure was not one the game has text for; otherwise `null`. */
  reference: string | null;
  /** Starts at 0 and grows by one at every `retry`; put it in the dependencies of a read effect. */
  attempt: number;
  reportFailure: (source: string, error: unknown) => void;
  reportSuccess: (source: string) => void;
  retry: () => void;
}

export function useRefreshFailure(): RefreshFailure {
  const { t } = useTranslation();
  const translate = useRef(t);
  translate.current = t;
  const [failures, setFailures] = useState<ReadonlyMap<string, string | null>>(new Map());
  const [attempt, setAttempt] = useState(0);

  const reportFailure = useCallback((source: string, error: unknown) => {
    const { reference } = describeError(error, translate.current, undefined, "read");
    setFailures((current) => new Map(current).set(source, reference));
  }, []);

  const reportSuccess = useCallback((source: string) => {
    setFailures((current) => {
      if (!current.has(source)) return current;
      const next = new Map(current);
      next.delete(source);
      return next;
    });
  }, []);

  const retry = useCallback(() => setAttempt((current) => current + 1), []);

  return useMemo(() => {
    const references = [...failures.values()].filter((value) => value !== null);
    return {
      failed: failures.size > 0,
      reference: references[0] ?? null,
      attempt,
      reportFailure,
      reportSuccess,
      retry,
    };
  }, [failures, attempt, reportFailure, reportSuccess, retry]);
}
