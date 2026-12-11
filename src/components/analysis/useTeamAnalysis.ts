import { useEffect, useState } from "react";
import {
  type AnalysisQuery,
  getTeamAnalysis,
  type TeamAnalysis,
} from "../../services/teamAnalysisService";

export type AnalysisStatus = "loading" | "ready" | "failed";

/** What an answer is for: the same question, whatever order the parts were built in. */
export function queryKey(query: AnalysisQuery): string {
  return JSON.stringify([
    query.teamId,
    query.season ?? null,
    query.competition,
    query.venue,
    query.last ?? null,
  ]);
}

/**
 * The analysis for a question, asked again when the question or the game date changes. An answer
 * that arrives after the question has changed is dropped, and a view never shows the answer to
 * another question.
 */
export function useTeamAnalysis(
  query: AnalysisQuery,
  currentDate: string,
): { analysis: TeamAnalysis | null; status: AnalysisStatus } {
  const [fetched, setFetched] = useState<{
    key: string;
    analysis: TeamAnalysis | null;
    failed: boolean;
  } | null>(null);
  const key = queryKey(query);

  // `key` stands for the whole query; `currentDate` is a refetch trigger, not read inside.
  useEffect(() => {
    let cancelled = false;
    getTeamAnalysis(query)
      .then((analysis) => {
        if (!cancelled) setFetched({ key, analysis, failed: false });
      })
      .catch(() => {
        if (!cancelled) setFetched({ key, analysis: null, failed: true });
      });
    return () => {
      cancelled = true;
    };
  }, [key, currentDate]);

  if (!fetched || fetched.key !== key) return { analysis: null, status: "loading" };
  return { analysis: fetched.analysis, status: fetched.failed ? "failed" : "ready" };
}
