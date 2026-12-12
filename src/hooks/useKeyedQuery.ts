import { useEffect, useRef, useState } from "react";
import { useGameStore } from "../store/gameStore";

export type QueryStatus = "loading" | "ready" | "failed";

/**
 * One read of the backend, asked again when `key` or `refresh` changes. `key` names the whole
 * question; the career the screen is in is added to it, so an answer fetched for another career,
 * another question or an earlier choice is never painted. `refresh` (the game date) asks the same
 * question again and keeps the answer shown meanwhile. A `null` key asks nothing.
 */
export function useKeyedQuery<T>(
  key: string | null,
  refresh: string,
  ask: () => Promise<T>,
): { data: T | null; status: QueryStatus } {
  const career = useGameStore((state) => state.gameState?.career_token ?? 0);
  const full = key === null ? null : `${career}|${key}`;
  const askRef = useRef(ask);
  askRef.current = ask;
  const [fetched, setFetched] = useState<{ key: string; data: T | null; failed: boolean } | null>(
    null,
  );

  // `refresh` is a refetch trigger, not read inside; `ask` is read through its ref, because a new
  // function on every render is not a new question.
  useEffect(() => {
    if (full === null) return;
    let cancelled = false;
    askRef
      .current()
      .then((data) => {
        if (!cancelled) setFetched({ key: full, data, failed: false });
      })
      .catch(() => {
        if (!cancelled) setFetched({ key: full, data: null, failed: true });
      });
    return () => {
      cancelled = true;
    };
  }, [full, refresh]);

  if (full === null || !fetched || fetched.key !== full) return { data: null, status: "loading" };
  return { data: fetched.data, status: fetched.failed ? "failed" : "ready" };
}
