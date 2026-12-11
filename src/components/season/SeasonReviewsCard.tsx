import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";

import {
  getSeasonReviewSeasons,
  type SeasonReviewListing,
} from "../../services/seasonReviewService";
import type { GameStateData } from "../../store/gameStore";
import { Card, CardBody, CardHeader, Select } from "../ui";
import SeasonReviewPanel from "./SeasonReviewPanel";

/** Reopen the review of any season the game kept one for. Reading it advances nothing. */
export default function SeasonReviewsCard({ gameState }: { gameState: GameStateData }) {
  const { t } = useTranslation();
  const selectId = useId();
  const [seasons, setSeasons] = useState<SeasonReviewListing[]>([]);
  const [chosen, setChosen] = useState<number | null>(null);
  const currentDate = gameState.clock.current_date;

  useEffect(() => {
    let cancelled = false;
    getSeasonReviewSeasons()
      .then((list) => {
        if (!cancelled) setSeasons(list);
      })
      .catch(() => {
        if (!cancelled) setSeasons([]);
      });
    return () => {
      cancelled = true;
    };
    // The date is a refetch trigger: a season ending adds a review.
  }, [currentDate]);

  return (
    <Card>
      <CardHeader>{t("seasonReview.reopen.title")}</CardHeader>
      <CardBody>
        {seasons.length === 0 ? (
          <p className="text-caption text-fg-muted">{t("seasonReview.reopen.empty")}</p>
        ) : (
          <div className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center gap-3">
              <label htmlFor={selectId} className="text-body text-fg-muted">
                {t("seasonReview.reopen.select")}
              </label>
              <Select
                id={selectId}
                selectSize="sm"
                value={chosen === null ? "" : String(chosen)}
                onChange={(event) =>
                  setChosen(event.target.value === "" ? null : Number(event.target.value))
                }
              >
                <option value="" disabled>
                  {t("seasonReview.reopen.choose")}
                </option>
                {seasons.map((listing) => (
                  <option key={listing.season} value={String(listing.season)}>
                    {`${listing.season} — ${listing.clubName}`}
                  </option>
                ))}
              </Select>
            </div>
            {chosen !== null && <SeasonReviewPanel season={chosen} gameState={gameState} />}
          </div>
        )}
      </CardBody>
    </Card>
  );
}
