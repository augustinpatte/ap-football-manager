import { useTranslation } from "react-i18next";

import { useKeyedQuery } from "../../hooks/useKeyedQuery";
import { getMatchAnalysis } from "../../services/analysisService";
import MatchReviewView from "./MatchReviewView";
import { type AnalysisNames, StatusNotes } from "./shared";

/** The analysis of one fixture, read when shown. */
export default function MatchReviewPanel({
  fixtureId,
  names,
  onSelectTeam,
  onSelectPlayer,
}: {
  fixtureId: string;
  names: AnalysisNames;
  onSelectTeam?: (clubId: string) => void;
  onSelectPlayer?: (playerId: string) => void;
}) {
  const { t } = useTranslation();
  const { data, status } = useKeyedQuery(fixtureId, "", () => getMatchAnalysis(fixtureId));
  return (
    <>
      <StatusNotes status={status} />
      {status === "ready" && !data && (
        <p className="text-body text-fg-muted">{t("analysis.match.none")}</p>
      )}
      {data && (
        <MatchReviewView
          review={data}
          names={names}
          onSelectTeam={onSelectTeam}
          onSelectPlayer={onSelectPlayer}
        />
      )}
    </>
  );
}
