import { useId, useMemo, useState } from "react";

import { milestoneSentence } from "../../lib/milestoneSentence";
import ExportButtons from "../export/ExportButtons";
import type { PlayerTimeline } from "../../services/playerTimelineService";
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

interface PlayerProfileTimelineCardProps {
  /** Named in an export of the timeline. */
  playerName: string;
  timeline: PlayerTimeline | null;
  status: TimelineStatus;
  clubName: (clubId: string) => string;
  competitionName: (competitionId: string) => string;
  formatDate: (date: string) => string;
  onSelectClub?: (clubId: string) => void;
  t: TranslateFn;
}

export default function PlayerProfileTimelineCard({
  playerName,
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
            {visible.length > 0 && (
              <div className="mb-3">
                <ExportButtons
                  build={() => ({
                    title: `${playerName} – ${t("playerProfile.timeline.title")}`,
                    notes: [
                      `${t("playerProfile.timeline.filterLabel")}: ${t(`playerProfile.timeline.filter.${filter}`)}`,
                      timeline.trackingSince
                        ? t("playerProfile.timeline.coverage", {
                            date: formatDate(timeline.trackingSince),
                          })
                        : t("playerProfile.timeline.coverageNone"),
                    ],
                    sections: [
                      {
                        columns: [t("playerProfile.development.date"), t("analysis.match.what")],
                        rows: visible.map((entry) => [
                          entry.date,
                          milestoneSentence(
                            entry,
                            {
                              club: entry.clubId ? clubName(entry.clubId) : "",
                              competition: entry.competitionId
                                ? competitionName(entry.competitionId)
                                : "",
                            },
                            t,
                          ),
                        ]),
                      },
                    ],
                  })}
                />
              </div>
            )}
            <p className="mb-3 text-caption text-fg-muted">
              {!timeline.followed
                ? t("playerProfile.timeline.notFollowed")
                : timeline.trackingSince
                  ? t("playerProfile.timeline.coverage", {
                      date: formatDate(timeline.trackingSince),
                    })
                  : t("playerProfile.timeline.coverageNone")}
            </p>
            {timeline.retired && !timeline.movementsKnown && (
              <p role="note" className="mb-3 text-caption text-fg-muted">
                {t("playerProfile.timeline.movesUnknown")}
              </p>
            )}
            {entries.length > 0 && (
              <div className="mb-3 flex flex-wrap items-center gap-3">
                <span id={filterLabelId} className="text-caption font-semibold text-fg-muted">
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
                        {milestoneSentence(entry, { club, competition }, t)}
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
