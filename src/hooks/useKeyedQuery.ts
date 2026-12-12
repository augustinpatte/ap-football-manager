import { useEffect, useRef, useState } from "react";
import { useGameStore } from "../store/gameStore";

export type QueryStatus = "loading" | "ready" | "failed";

/**
 * One read of the backend, asked again when `key` or `refresh` changes. `key` names the whole
 * question; the career the screen is in is added to it, so an answer fetched for another career,
 * another question or an earlier choice is never painted. `refresh` (the game date) asks the same
 * question again and keeps the answer shown meanwhile. A `null` key asks nothing.
 *
 * `keepWithin` names what may stay on screen while the next answer loads (the same club's table
 * under another sort or filter), so the controls a reader is using do not vanish under them. The
 * status says `loading` meanwhile; an answer is never kept across careers or across that name.
 */
export function useKeyedQuery<T>(
  key: string | null,
  refresh: string,
  ask: () => Promise<T>,
  keepWithin?: string,
): { data: T | null; status: QueryStatus } {
  const career = useGameStore((state) => state.gameState?.career_token ?? 0);
  const full = key === null ? null : `${career}|${key}`;
  const group = keepWithin === undefined ? null : `${career}|${keepWithin}`;
  const askRef = useRef(ask);
  askRef.current = ask;
  const [fetched, setFetched] = useState<{
    key: string;
    group: string | null;
    data: T | null;
    failed: boolean;
  } | null>(null);

  // `refresh` is a refetch trigger, not read inside; `ask` is read through its ref, because a new
  // function on every render is not a new question.
  useEffect(() => {
    if (full === null) return;
    let cancelled = false;
    askRef
      .current()
      .then((data) => {
        if (!cancelled) setFetched({ key: full, group, data, failed: false });
      })
      .catch(() => {
        if (!cancelled) setFetched({ key: full, group, data: null, failed: true });
      });
    return () => {
      cancelled = true;
    };
  }, [full, group, refresh]);

  if (full === null || !fetched || fetched.key !== full) {
    const held = group !== null && fetched?.group === group ? fetched.data : null;
    return { data: held, status: "loading" };
  }
  return { data: fetched.data, status: fetched.failed ? "failed" : "ready" };
}
