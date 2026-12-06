import { useId } from "react";
import type { CareerBackgroundData, CareerEntry, EarlierCareerData } from "../../store/gameStore";
import { Badge, Card, CardBody, CardHeader } from "../ui";
import PlayerProfileRecordedPast from "./PlayerProfileRecordedPast";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

interface PlayerProfileCareerHistoryCardProps {
  career: CareerEntry[];
  /** `unavailable`: the data has no career for this player before this game, and none is invented. */
  earlierCareer?: EarlierCareerData;
  /** What an imported source records of his career before this game. */
  background?: CareerBackgroundData | null;
  careerStartYear?: number;
  t: TranslateFn;
}

export default function PlayerProfileCareerHistoryCard({
  career,
  earlierCareer,
  background,
  careerStartYear,
  t,
}: PlayerProfileCareerHistoryCardProps) {
  const pastId = useId();
  const playedId = useId();
  const recorded = background && background.spells.length > 0 ? background : null;
  // "No verified record" is false once the past is shown.
  const unavailable = earlierCareer === "unavailable" && !recorded;
  return (
    <Card>
      <CardHeader>{t("playerProfile.careerHistory")}</CardHeader>
      <CardBody>
        {recorded && (
          <PlayerProfileRecordedPast
            background={recorded}
            careerStartYear={careerStartYear}
            headingId={pastId}
            t={t}
          />
        )}
        {career.length > 0 ? (
          <div className={recorded ? "mt-4" : undefined}>
            {recorded && (
              <h4
                id={playedId}
                className="mb-2 text-caption font-heading font-bold uppercase tracking-label text-fg-muted"
              >
                {t("playerProfile.background.inThisCareer")}
              </h4>
            )}
            <table
              aria-labelledby={recorded ? playedId : undefined}
              className="w-full table-fixed text-xs"
            >
              <thead>
                <tr className="border-b border-gray-200 dark:border-navy-500 text-gray-400 dark:text-gray-500 font-heading font-bold uppercase tracking-wider">
                  <th className="pb-2 pr-4 text-left font-bold">{t("common.team")}</th>
                  <th className="pb-2 w-[14%] text-right font-bold">{t("playerProfile.season")}</th>
                  <th className="pb-2 w-[14%] text-right font-bold">{t("playerProfile.apps")}</th>
                  <th className="pb-2 w-[14%] text-right font-bold">{t("playerProfile.goals")}</th>
                  <th className="pb-2 w-[14%] text-right font-bold">
                    {t("playerProfile.assists")}
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-gray-100 dark:divide-navy-600">
                {career.map((entry, index) => (
                  <tr key={`${entry.team_id}-${entry.season}-${index}`}>
                    <td
                      className="py-2 pr-4 font-semibold text-gray-800 dark:text-gray-200 truncate"
                      title={entry.team_name}
                    >
                      {entry.team_name}
                      {entry.synthetic && (
                        <Badge className="ml-2 align-middle">
                          {t("playerProfile.careerSimulated")}
                        </Badge>
                      )}
                    </td>
                    <td className="py-2 text-right text-gray-400 dark:text-gray-500 tabular-nums">
                      {entry.season}/{entry.season + 1}
                    </td>
                    <td className="py-2 text-right text-gray-500 dark:text-gray-400 tabular-nums">
                      {entry.appearances}
                    </td>
                    <td className="py-2 text-right text-gray-500 dark:text-gray-400 tabular-nums">
                      {entry.goals}
                    </td>
                    <td className="py-2 text-right text-gray-500 dark:text-gray-400 tabular-nums">
                      {entry.assists}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            {career.some((entry) => entry.synthetic) && (
              <p className="mt-3 text-caption text-fg-muted">
                {t("playerProfile.careerSimulatedNote")}
              </p>
            )}
            {unavailable && (
              <p className="mt-3 text-caption text-fg-muted">
                {t("playerProfile.careerUnavailable")}
              </p>
            )}
          </div>
        ) : recorded ? null : unavailable ? (
          <p className="text-body text-fg-muted py-4">{t("playerProfile.careerUnavailable")}</p>
        ) : (
          <p className="text-sm text-gray-400 dark:text-gray-500 text-center py-4">
            {t("playerProfile.noCareer")}
          </p>
        )}
      </CardBody>
    </Card>
  );
}
