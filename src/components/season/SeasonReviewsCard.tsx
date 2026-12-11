import { useEffect, useId, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import {
  getSeasonReviewSeasons,
  type SeasonReviewListing,
} from "../../services/seasonReviewService";
import type { GameStateData } from "../../store/gameStore";
import { Card, CardBody, CardHeader, Select } from "../ui";
import SeasonReviewPanel from "./SeasonReviewPanel";

/** The identity of a retained review: the season alone repeats when the manager changes club. */
const identityOf = (listing: SeasonReviewListing) => `${listing.clubId}|${listing.season}`;

const ALL_CLUBS = "";

/**
 * Reopen any review the career kept, at the current club or a former one, also while the manager
 * has no club. Reading advances nothing.
 */
export default function SeasonReviewsCard({ gameState }: { gameState: GameStateData }) {
  const { t } = useTranslation();
  const clubSelectId = useId();
  const seasonSelectId = useId();
  const [listing, setListing] = useState<SeasonReviewListing[]>([]);
  const [clubChoice, setClubChoice] = useState<string | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const currentDate = gameState.clock.current_date;
  const currentClub = gameState.manager.team_id ?? null;

  useEffect(() => {
    let cancelled = false;
    getSeasonReviewSeasons()
      .then((list) => {
        if (!cancelled) setListing(list);
      })
      .catch(() => {
        if (!cancelled) setListing([]);
      });
    return () => {
      cancelled = true;
    };
    // The date is a refetch trigger: a season ending adds a review; a new club ends the old list.
  }, [currentDate, currentClub]);

  const clubs = useMemo(() => {
    const seen = new Map<string, string>();
    for (const entry of listing)
      if (!seen.has(entry.clubId)) seen.set(entry.clubId, entry.clubName);
    return [...seen.entries()];
  }, [listing]);

  // Until the manager picks, the current club's reviews are shown, or everything without a club.
  const defaultClub =
    currentClub && clubs.some(([id]) => id === currentClub) ? currentClub : ALL_CLUBS;
  const clubFilter =
    clubChoice !== null && (clubChoice === ALL_CLUBS || clubs.some(([id]) => id === clubChoice))
      ? clubChoice
      : defaultClub;
  const visible = listing.filter(
    (entry) => clubFilter === ALL_CLUBS || entry.clubId === clubFilter,
  );
  // A choice that the list no longer holds (another club, a new career) is no choice.
  const selected = visible.find((entry) => identityOf(entry) === chosen) ?? null;

  return (
    <Card>
      <CardHeader>{t("seasonReview.reopen.title")}</CardHeader>
      <CardBody>
        {listing.length === 0 ? (
          <p className="text-caption text-fg-muted">{t("seasonReview.reopen.empty")}</p>
        ) : (
          <div className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center gap-3">
              {clubs.length > 1 && (
                <>
                  <label htmlFor={clubSelectId} className="text-body text-fg-muted">
                    {t("seasonReview.reopen.club")}
                  </label>
                  <Select
                    id={clubSelectId}
                    selectSize="sm"
                    value={clubFilter}
                    onChange={(event) => {
                      setClubChoice(event.target.value);
                      setChosen(null);
                    }}
                  >
                    <option value={ALL_CLUBS}>{t("seasonReview.reopen.allClubs")}</option>
                    {clubs.map(([id, name]) => (
                      <option key={id} value={id}>
                        {name}
                      </option>
                    ))}
                  </Select>
                </>
              )}
              <label htmlFor={seasonSelectId} className="text-body text-fg-muted">
                {t("seasonReview.reopen.select")}
              </label>
              <Select
                id={seasonSelectId}
                selectSize="sm"
                value={selected ? identityOf(selected) : ""}
                onChange={(event) =>
                  setChosen(event.target.value === "" ? null : event.target.value)
                }
              >
                <option value="" disabled>
                  {t("seasonReview.reopen.choose")}
                </option>
                {visible.map((entry) => (
                  <option key={identityOf(entry)} value={identityOf(entry)}>
                    {t(
                      entry.partialTenure
                        ? "seasonReview.reopen.optionPartial"
                        : "seasonReview.reopen.option",
                      { season: entry.season, club: entry.clubName },
                    )}
                  </option>
                ))}
              </Select>
            </div>
            {/* Announces the choice (the panel's own text is too long to be a live region). */}
            <p role="status" className="sr-only">
              {selected
                ? t("seasonReview.reopen.opened", {
                    club: selected.clubName,
                    season: selected.season,
                  })
                : ""}
            </p>
            {selected && (
              <SeasonReviewPanel
                season={selected.season}
                clubId={selected.clubId}
                gameState={gameState}
              />
            )}
          </div>
        )}
      </CardBody>
    </Card>
  );
}
