import { useId, useMemo, useState } from "react";

import type { PlayerTimeline, TimelineEntry } from "../../services/playerTimelineService";
import { Badge, Button, Card, CardBody, CardHeader, SegmentedControl } from "../ui";
import type { TimelineStatus } from "./usePlayerTimeline";
import {
  TIMELINE_FILTERS,
  TIMELINE_PAGE,
  type TimelineFilter,
  categoryOf,
  filterEntries,
  isKnownKind,
  newestFirst,
} from "./PlayerProfileTimeline.helpers";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** A match mark is stored in tenths (92 is a 9.2). */
function ratingOf(value: number): string {
  return (value / 10).toFixed(1);
}

/** The labels the awards screens already carry, so an honour reads the same everywhere. */
const AWARD_LABEL_KEYS: Record<string, string> = {
  goldenBoot: "awardsCeremony.goldenBoot",
  playerOfYear: "awardsCeremony.playerOfYear",
  assistKing: "tournaments.awards.assistKingTitle",
  cleanSheetKing: "tournaments.awards.goldenGloveTitle",
  youngPlayer: "tournaments.awards.youngPlayerTitle",
};

interface PlayerProfileTimelineCardProps {
  timeline: PlayerTimeline | null;
  status: TimelineStatus;
  clubName: (clubId: string) => string;
  competitionName: (competitionId: string) => string;
  formatDate: (date: string) => string;
  onSelectClub?: (clubId: string) => void;
  t: TranslateFn;
}

function sentenceOf(
  entry: TimelineEntry,
  names: { club: string; competition: string },
  t: TranslateFn,
): string {
  const award = AWARD_LABEL_KEYS[entry.detail];
  return t(`playerProfile.timeline.kind.${entry.kind}`, {
    club: names.club,
    competition: names.competition,
    value: entry.value,
    injury: t(entry.detail, { defaultValue: entry.detail }),
    rating: ratingOf(entry.value),
    award: award ? t(award) : entry.detail,
    from: entry.detail,
  });
}

export default function PlayerProfileTimelineCard({
  timeline,
  status,
  clubName,
  competitionName,
  formatDate,
  onSelectClub,
  t,
}: PlayerProfileTimelineCardProps) {
  const labelId = useId();
  const filterLabelId = useId();
  const [filter, setFilter] = useState<TimelineFilter>("all");
  const [shown, setShown] = useState(TIMELINE_PAGE);

  const entries = useMemo(
    () => newestFirst((timeline?.entries ?? []).filter((entry) => isKnownKind(entry.kind))),
    [timeline],
  );
  const visible = filterEntries(entries, filter);
  const page = visible.slice(0, shown);

  // A player the game could not answer for is left out, as the career history is when empty.
  if (status === "ready" && !timeline) return null;

  return (
    <Card>
      <CardHeader>
        <span id={labelId}>{t("playerProfile.timeline.title")}</span>
      </CardHeader>
      <CardBody>
        {status === "loading" && (
          <p role="status" className="text-caption text-fg-muted">
            {t("playerProfile.timeline.loading")}
          </p>
        )}
        {status === "failed" && (
          <p role="alert" className="text-caption text-danger">
            {t("playerProfile.timeline.failed")}
          </p>
        )}
        {timeline && (
          <>
            <p className="mb-3 text-caption text-fg-muted">
              {!timeline.followed
                ? t("playerProfile.timeline.notFollowed")
                : timeline.trackingSince
                  ? t("playerProfile.timeline.coverage", {
                      date: formatDate(timeline.trackingSince),
                    })
                  : t("playerProfile.timeline.coverageNone")}
            </p>
            {entries.length > 0 && (
              <div className="mb-3 flex flex-wrap items-center gap-3">
                <span
                  id={filterLabelId}
                  className="text-caption font-heading font-bold uppercase tracking-label text-fg-muted"
                >
                  {t("playerProfile.timeline.filterLabel")}
                </span>
                <SegmentedControl
                  labelledBy={filterLabelId}
                  options={TIMELINE_FILTERS.map((value) => ({
                    value,
                    label: t(`playerProfile.timeline.filter.${value}`),
                  }))}
                  value={filter}
                  onChange={(value) => {
                    setFilter(value);
                    setShown(TIMELINE_PAGE);
                  }}
                />
              </div>
            )}
            {visible.length === 0 ? (
              <p className="text-caption text-fg-muted">{t("playerProfile.timeline.empty")}</p>
            ) : (
              <ol aria-labelledby={labelId} className="divide-y divide-line">
                {page.map((entry) => {
                  const club = entry.clubId ? clubName(entry.clubId) : "";
                  const competition = entry.competitionId
                    ? competitionName(entry.competitionId)
                    : "";
                  return (
                    <li
                      key={entry.key}
                      className="flex flex-wrap items-baseline gap-x-3 gap-y-1 py-2"
                    >
                      <time
                        dateTime={entry.date}
                        className="w-40 shrink-0 text-caption text-fg-muted tabular-nums"
                      >
                        {entry.precision === "observed"
                          ? t("playerProfile.timeline.dateObserved", {
                              date: formatDate(entry.date),
                            })
                          : formatDate(entry.date)}
                      </time>
                      <Badge>{t(`playerProfile.timeline.filter.${categoryOf(entry.kind)}`)}</Badge>
                      <span className="min-w-0 flex-1 text-body text-fg">
                        {sentenceOf(entry, { club, competition }, t)}
                      </span>
                      {onSelectClub && entry.clubId && club && (
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => onSelectClub(entry.clubId)}
                        >
                          {t("playerProfile.timeline.openClub", { club })}
                        </Button>
                      )}
                    </li>
                  );
                })}
              </ol>
            )}
            {visible.length > page.length && (
              <Button
                variant="ghost"
                size="sm"
                className="mt-3"
                onClick={() => setShown((count) => count + TIMELINE_PAGE)}
              >
                {t("playerProfile.timeline.showMore", { count: visible.length - page.length })}
              </Button>
            )}
          </>
        )}
      </CardBody>
    </Card>
  );
}
