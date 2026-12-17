import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { useRefreshFailure } from "../../hooks/useRefreshFailure";
import { formatDate } from "../../lib/dateFormatting";
import { formatExactMoney, formatWeeklyWage } from "../../lib/helpers";
import {
  getRecruitmentStatus,
  type RecruitmentStatus,
} from "../../services/squadManagementService";
import { Badge, Button, Card, CardBody, ProgressBar, RefreshFailedNotice } from "../ui";

interface RecruitmentStatusCardProps {
  /** Whatever changes when the game does: a new value reads the status again. */
  refreshKey: unknown;
  className?: string;
  /** Whether the groups, priorities and talks show from the start; the progress and what stands
   *  in the way always do. */
  startsOpen?: boolean;
  /**
   * Where the waiting proposals are answered (the Staff screen), for a card shown elsewhere. It is
   * only offered when something is waiting for the manager: authority and ceilings are never
   * changed from here.
   */
  onOpenApprovals?: () => void;
}

/**
 * Why the staff is, or is not, recruiting: the squad against the size the manager asked for, what it
 * is looking for, what is in hand and what stands in the way. Everything is the backend's reading.
 */
export default function RecruitmentStatusCard({
  refreshKey,
  className = "",
  startsOpen = true,
  onOpenApprovals,
}: RecruitmentStatusCardProps) {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<RecruitmentStatus | null>(null);
  const refresh = useRefreshFailure();
  const { reportFailure, reportSuccess, attempt } = refresh;
  const blockersId = useId();
  const detailsId = useId();
  const [open, setOpen] = useState(startsOpen);

  useEffect(() => {
    let current = true;
    void (async () => {
      try {
        const answer = await getRecruitmentStatus();
        if (!current) return;
        setStatus(answer);
        reportSuccess("status");
      } catch (error) {
        if (current) reportFailure("status", error);
      }
    })();
    return () => {
      current = false;
    };
  }, [refreshKey, attempt, reportFailure, reportSuccess]);

  if (!status) {
    // Nothing to be stale yet: a quiet line, which does not interrupt whatever else the screen
    // is saying, and a way to ask again.
    return refresh.failed ? (
      <div role="status" className={`flex flex-wrap items-center gap-2 ${className}`}>
        <p className="text-caption text-fg-muted">{t("errors.refreshFailedTitle")}</p>
        <Button size="sm" variant="outline" onClick={refresh.retry}>
          {t("errors.refreshFailedRetry")}
        </Button>
      </div>
    ) : null;
  }

  const position = (group: string) => t(`common.positions.${group}`);
  const search = status.lastSearch;

  return (
    <Card className={className}>
      <CardBody className="flex flex-col gap-3">
        {refresh.failed ? (
          <RefreshFailedNotice onRetry={refresh.retry} reference={refresh.reference} />
        ) : null}
        <div className="flex flex-wrap items-center gap-3">
          <h3 className="font-heading text-lead uppercase tracking-label text-fg">
            {t("recruitment.title")}
          </h3>
          <Button
            size="sm"
            variant="outline"
            aria-expanded={open}
            aria-controls={detailsId}
            onClick={() => setOpen((shown) => !shown)}
          >
            {t(open ? "recruitment.hideDetails" : "recruitment.showDetails")}
          </Button>
        </div>
        <p className="text-caption text-fg-muted">
          {t("recruitment.policy", {
            buying: t(`staff.delegation.policy.buyingStance.${status.buying}`),
            selling: t(`staff.delegation.policy.sellingStance.${status.selling}`),
          })}
        </p>
        <p role="status" className="text-body font-bold text-fg">
          {t(`recruitment.phase.${status.phase}`)}
        </p>
        {status.exchange ? (
          <section className="rounded-lg border border-line bg-sunken p-3">
            <h4 className="text-body font-bold text-fg">{t("recruitment.exchange.title")}</h4>
            <p className="mt-1 text-body text-fg">
              {t(`recruitment.exchange.stage.${status.exchange.stage}`, {
                target: status.exchange.targetName,
                outgoing: status.exchange.outgoingName,
                gain: status.exchange.gain,
              })}
            </p>
            {status.exchange.waitingFor ? (
              <p className="mt-1 text-caption text-fg-muted">
                {t(`recruitment.exchange.waiting.${status.exchange.waitingFor}`, {
                  outgoing: status.exchange.outgoingName,
                })}
              </p>
            ) : null}
          </section>
        ) : search?.exchange_blocker === "noExpendable" ||
          search?.exchange_blocker === "windowClosed" ? (
          <p className="text-caption text-fg-muted">
            {t(`recruitment.exchange.blocker.${search.exchange_blocker}`)}
          </p>
        ) : null}
        {status.approvalsWaiting > 0 || status.offersWaiting > 0 ? (
          <div className="flex flex-wrap items-center gap-3">
            <p className="text-body text-fg">
              {t("recruitment.approvals", {
                count: status.approvalsWaiting,
                offers: status.offersWaiting,
              })}
            </p>
            {onOpenApprovals && status.approvalsWaiting > 0 ? (
              <Button size="sm" variant="outline" onClick={onOpenApprovals}>
                {t("recruitment.openApprovals")}
              </Button>
            ) : null}
          </div>
        ) : null}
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
        <div id={detailsId} hidden={!open} className={open ? "flex flex-col gap-3" : ""}>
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
        </div>
        {status.blockers.length > 0 ? (
          <section className="rounded-lg border border-warning bg-warning-tint p-3">
            <h4 id={blockersId} className="text-body font-bold text-fg">
              {t("recruitment.blockers")}
            </h4>
            <ul aria-labelledby={blockersId} className="mt-1 grid gap-1 text-body text-fg">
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
          </section>
        ) : null}
        {search?.looked_for_upgrades ? (
          <p className="text-caption text-fg-muted">
            {t("recruitment.lastSearchUpgrades", {
              noBetter: search.no_better_player,
              notWorth: search.not_worth_it,
            })}
          </p>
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
