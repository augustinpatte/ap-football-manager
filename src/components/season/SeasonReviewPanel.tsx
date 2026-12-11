import { useTranslation } from "react-i18next";

import { competitionDisplayName } from "../../lib/competitionName";
import { formatDate } from "../../lib/dateFormatting";
import { formatVal } from "../../lib/helpers";
import type { GameStateData } from "../../store/gameStore";
import { localizedRoundName } from "../tournaments/TournamentsTab.helpers";
import SeasonReviewView from "./SeasonReviewView";
import { useSeasonReview } from "./useSeasonReview";

interface SeasonReviewPanelProps {
  season: number;
  /** The club whose review it is; the manager's current club when not given. */
  clubId?: string | null;
  gameState: GameStateData;
}

/** One season's review, loaded for a season number: after a rollover, or reopened later. */
export default function SeasonReviewPanel({
  season,
  clubId = null,
  gameState,
}: SeasonReviewPanelProps) {
  const { t, i18n } = useTranslation();
  const { review, status } = useSeasonReview(season, clubId);

  if (status === "loading") {
    return (
      <p role="status" className="text-caption text-fg-muted">
        {t("seasonReview.loading")}
      </p>
    );
  }
  if (status === "failed") {
    return (
      <p role="alert" className="text-caption text-danger">
        {t("seasonReview.failed")}
      </p>
    );
  }
  if (!review) {
    return (
      <p role="note" className="text-caption text-fg-muted">
        {t("seasonReview.notRecorded")}
      </p>
    );
  }
  return (
    <SeasonReviewView
      review={review}
      clubName={(id) => gameState.teams.find((team) => team.id === id)?.name ?? ""}
      competitionName={(id, fallback) => {
        const competition = gameState.competitions?.find((c) => c.id === id);
        return competition ? competitionDisplayName(competition, t) : fallback;
      }}
      roundName={(name) => localizedRoundName(t, name)}
      formatDate={(date) => formatDate(date, i18n.language)}
      formatMoney={(amount) => formatVal(amount)}
      t={t}
    />
  );
}
