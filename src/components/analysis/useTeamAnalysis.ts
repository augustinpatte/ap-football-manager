import { type QueryStatus, useKeyedQuery } from "../../hooks/useKeyedQuery";
import {
  type AnalysisQuery,
  getTeamAnalysis,
  type TeamAnalysis,
} from "../../services/teamAnalysisService";

export type AnalysisStatus = QueryStatus;

/** What an answer is for: the same question, whatever order the parts were built in. */
export function queryKey(query: AnalysisQuery): string {
  return JSON.stringify([
    query.teamId,
    query.season ?? null,
    query.competition,
    query.competitionId ?? null,
    query.benchmark ?? "competition",
    query.venue,
    query.last ?? null,
  ]);
}

/** The analysis for a question, asked again when the question or the game date changes. */
export function useTeamAnalysis(
  query: AnalysisQuery,
  currentDate: string,
): { analysis: TeamAnalysis | null; status: AnalysisStatus } {
  const { data, status } = useKeyedQuery(
    queryKey(query),
    currentDate,
    () => getTeamAnalysis(query),
    query.teamId,
  );
  return { analysis: data, status };
}
