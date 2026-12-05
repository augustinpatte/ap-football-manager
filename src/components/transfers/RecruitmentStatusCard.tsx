import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { formatDate } from "../../lib/dateFormatting";
import { formatExactMoney, formatWeeklyWage } from "../../lib/helpers";
import {
  getRecruitmentStatus,
  type RecruitmentStatus,
} from "../../services/squadManagementService";
import { Badge, Card, CardBody, ProgressBar } from "../ui";

interface RecruitmentStatusCardProps {
  /** Whatever changes when the game does: a new value reads the status again. */
  refreshKey: unknown;
}

/**
 * Why the staff is, or is not, recruiting: the squad against the size the manager asked for, what it
 * is looking for, what is in hand and what stands in the way. Everything is the backend's reading.
 */
export default function RecruitmentStatusCard({ refreshKey }: RecruitmentStatusCardProps) {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<RecruitmentStatus | null>(null);

  // A status that cannot be read is left off the screen, which still works without it.
  useEffect(() => {
    let current = true;
    void (async () => {
      try {
        const answer = await getRecruitmentStatus();
        if (current) setStatus(answer);
      } catch (err) {
        console.error("Failed to read the recruitment status:", err);
        if (current) setStatus(null);
      }
    })();
    return () => {
      current = false;
    };
  }, [refreshKey]);

  if (!status) return null;

  const position = (group: string) => t(`common.positions.${group}`);
  const search = status.lastSearch;

  return (
    <Card className="mb-4">
      <CardBody className="flex flex-col gap-3">
        <h3 className="font-heading text-lead uppercase tracking-label text-fg">
          {t("recruitment.title")}
        </h3>
        <div>
          <p className="text-body text-fg">
            {t("recruitment.progress", {
              planned: status.plannedSize,
              preferred: status.preferredSize,
            })}
          </p>
          <ProgressBar
            variant="primary"
            value={(status.plannedSize / Math.max(1, status.preferredSize)) * 100}
          />
        </div>
        <ul className="flex flex-wrap gap-3 text-body text-fg">
          {status.groups.map((group) => (
            <li key={group.group} className="flex items-center gap-1">
              <span>
                {t("recruitment.group", {
                  group: position(group.group),
                  have: group.have,
                  want: group.want,
                })}
              </span>
              {group.urgent ? (
                <Badge variant="danger" size="sm">
                  {t("recruitment.urgent")}
                </Badge>
              ) : null}
            </li>
          ))}
        </ul>
        <p className="text-caption text-fg-muted">
          {t("recruitment.means", {
            money: formatExactMoney(status.transferMoney),
            wage: formatWeeklyWage(status.wageRoom),
            places: status.usablePlaces,
          })}
        </p>
        <section>
          <h4 className="text-body font-bold text-fg">{t("recruitment.priorities")}</h4>
          {status.priorities.length === 0 ? (
            <p className="text-caption text-fg-muted">{t("recruitment.noPriority")}</p>
          ) : (
            <ul className="mt-1 grid gap-1 text-body text-fg">
              {status.priorities.map((priority) => (
                <li key={`${priority.group}-${priority.kind}`}>
                  {position(priority.group)} · {t(`recruitment.kind.${priority.kind}`)}
                </li>
              ))}
            </ul>
          )}
        </section>
        {status.talks.length > 0 ? (
          <section>
            <h4 className="text-body font-bold text-fg">{t("recruitment.talks")}</h4>
            <ul className="mt-1 grid gap-1 text-body text-fg">
              {status.talks.map((talk) => (
                <li key={talk.playerId}>
                  <span>{talk.playerName}</span> · {position(talk.group)}
                </li>
              ))}
            </ul>
          </section>
        ) : null}
        {status.blockers.length > 0 ? (
          <ul className="grid gap-1 rounded-lg border border-warning bg-warning-tint p-3 text-body text-fg">
            {status.blockers.map((blocker) => (
              <li key={blocker}>
                {t(`recruitment.blocker.${blocker}`, {
                  date: status.windowOpensOn
                    ? formatDate(status.windowOpensOn, i18n.language)
                    : "—",
                })}
              </li>
            ))}
          </ul>
        ) : null}
        {search ? (
          <p className="text-caption text-fg-muted">
            {t("recruitment.lastSearch", {
              date: formatDate(search.date, i18n.language),
              weighed: search.weighed,
              overpriced: search.overpriced,
              unaffordable: search.unaffordable,
              unwilling: search.unwilling,
              notPossible: search.not_possible,
            })}
          </p>
        ) : null}
      </CardBody>
    </Card>
  );
}
