import { useTranslation } from "react-i18next";
import { competitionDisplayName } from "../../lib/competitionName";
import { formatOrdinal } from "../../lib/ordinal";
import { passSplitLines } from "../analysis/analysis.helpers";
import { positionGroupKey } from "../analysis/positionKeys";
import { Card, CardBody, CardHeader } from "../ui";
import PlayerProfileStatCard from "./PlayerProfileStatCard";
import type { PlayerAdvancedStatsSummary } from "./PlayerProfile.helpers";

type TranslateFn = (key: string, options?: Record<string, unknown>) => string;

interface PlayerProfileAdvancedStatsCardProps {
  summary: PlayerAdvancedStatsSummary;
  t: TranslateFn;
}

function resolveLabel(t: TranslateFn, key: string, fallback: string): string {
  const translated = t(key);
  return translated === key ? fallback : translated;
}

function formatRate(value: number | null): string {
  if (value === null) {
    return "-";
  }

  return value.toFixed(2);
}

function formatPercentage(value: number | null): string {
  if (value === null) {
    return "-";
  }

  return Number.isInteger(value) ? `${value}%` : `${value.toFixed(1)}%`;
}

function formatPasses(completed: number, attempted: number): string {
  return attempted > 0 ? `${completed} / ${attempted}` : "-";
}

function AdvancedStatCard({
  label,
  primaryValue,
  secondaryLabel,
  secondaryValue,
  percentile,
  percentileLabel,
  percentileUnavailableLabel,
  careerLine,
}: {
  label: string;
  primaryValue: string;
  secondaryLabel: string;
  secondaryValue: string;
  percentile: number | null;
  percentileLabel: string;
  percentileUnavailableLabel: string;
  careerLine: string | null;
}) {
  const { t, i18n } = useTranslation();
  return (
    <PlayerProfileStatCard
      label={label}
      headerRight={
        <span
          title={percentile === null ? percentileUnavailableLabel : percentileLabel}
          className="font-heading font-bold text-sm tabular-nums text-gray-700 dark:text-gray-200"
        >
          {percentile === null ? "-" : formatOrdinal(percentile, i18n.language, t)}
        </span>
      }
    >
      <div className="mt-auto flex items-baseline justify-between gap-3">
        <span className="font-heading font-bold text-2xl text-gray-800 dark:text-gray-100 tabular-nums">
          {primaryValue}
        </span>
        <span className="text-right">
          <span className="block text-[11px] uppercase tracking-wider text-gray-400 dark:text-gray-500">
            {secondaryLabel}
          </span>
          <span className="block font-heading font-bold text-sm text-gray-700 dark:text-gray-200 tabular-nums">
            {secondaryValue}
          </span>
        </span>
      </div>
      {careerLine && <p className="mt-1 text-caption text-fg-muted tabular-nums">{careerLine}</p>}
    </PlayerProfileStatCard>
  );
}

/** Which matches the figures are, who they are ranked against, or why they are not ranked. */
function ScopeNote({ summary, t }: PlayerProfileAdvancedStatsCardProps) {
  const group = summary.peerGroup;
  const league =
    group &&
    competitionDisplayName(
      {
        name: group.competitionName,
        name_key: group.competitionNameKey,
        country_id: group.countryId,
      },
      t,
    );
  return (
    <div className="mb-3 flex flex-col gap-1 text-caption text-fg-muted">
      {group?.position && (
        <p>
          {t("playerProfile.percentileScope", {
            group: t(positionGroupKey(group.position)),
            league,
            peers: group.peers,
            minutes: group.minutesRequired,
          })}
        </p>
      )}
      {summary.noPercentile && (
        <p>
          {t(`playerProfile.noPercentile.${summary.noPercentile}`, {
            minutes: group?.minutesRequired,
          })}
        </p>
      )}
      <p>{t("analysis.passNote")}</p>
      {(summary.metrics.passes.split?.length ?? 0) > 1 && (
        <>
          <p>{t("analysis.players.passMixed")}</p>
          <ul className="list-disc pl-5">
            {passSplitLines(t, summary.metrics.passes.split ?? []).map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </>
      )}
      {summary.metrics.passes.family && (
        <p>
          {t("analysis.players.column.passDefinition")}:{" "}
          {t(`analysis.players.passDefinitionValue.${summary.metrics.passes.family}`)}
        </p>
      )}
    </div>
  );
}

export default function PlayerProfileAdvancedStatsCard({
  summary,
  t,
}: PlayerProfileAdvancedStatsCardProps) {
  const labels = {
    title: t("playerProfile.advancedStats"),
    shots: resolveLabel(t, "playerProfile.shots", "Shots"),
    shotsOnTarget: resolveLabel(t, "playerProfile.shotsOnTarget", "Shots On Target"),
    passes: resolveLabel(t, "playerProfile.passes", "Passes"),
    tacklesWon: resolveLabel(t, "playerProfile.tacklesWon", "Tackles Won"),
    interceptions: resolveLabel(t, "playerProfile.interceptions", "Interceptions"),
    foulsCommitted: resolveLabel(t, "playerProfile.foulsCommitted", "Fouls Committed"),
    per90: resolveLabel(t, "playerProfile.per90", "Per 90"),
    passAccuracy: resolveLabel(t, "playerProfile.passAccuracy", "Pass Accuracy"),
    percentile: resolveLabel(t, "playerProfile.percentile", "Percentile"),
    percentileUnavailable: resolveLabel(
      t,
      "playerProfile.percentileUnavailable",
      "Percentile unavailable",
    ),
    detailNotRecorded: resolveLabel(
      t,
      "playerProfile.detailNotRecorded",
      "Detailed match statistics are not recorded for matches played in the background.",
    ),
  };

  const career = summary.career;
  const rows = [
    {
      id: "shots",
      label: labels.shots,
      primaryValue: String(summary.metrics.shots.total),
      secondaryLabel: labels.per90,
      secondaryValue: formatRate(summary.metrics.shots.per90),
      percentile: summary.metrics.shots.percentile,
      career: career?.shots,
    },
    {
      id: "shotsOnTarget",
      label: labels.shotsOnTarget,
      primaryValue: String(summary.metrics.shotsOnTarget.total),
      secondaryLabel: labels.per90,
      secondaryValue: formatRate(summary.metrics.shotsOnTarget.per90),
      percentile: summary.metrics.shotsOnTarget.percentile,
      career: career?.shotsOnTarget,
    },
    {
      id: "passes",
      label: labels.passes,
      // No attempt at all means the passes were not recorded (the 2D engine named no passer),
      // which a "0 / 0" would report as a player who never passed.
      primaryValue: formatPasses(
        summary.metrics.passes.completed,
        summary.metrics.passes.attempted,
      ),
      secondaryLabel: labels.passAccuracy,
      secondaryValue: formatPercentage(summary.metrics.passes.accuracy),
      percentile: summary.metrics.passes.percentile,
      career: career?.passesAttempted
        ? formatPasses(career.passesCompleted, career.passesAttempted)
        : null,
    },
    {
      id: "tacklesWon",
      label: labels.tacklesWon,
      primaryValue: String(summary.metrics.tacklesWon.total),
      secondaryLabel: labels.per90,
      secondaryValue: formatRate(summary.metrics.tacklesWon.per90),
      percentile: summary.metrics.tacklesWon.percentile,
      career: career?.tacklesWon,
    },
    {
      id: "interceptions",
      label: labels.interceptions,
      primaryValue: String(summary.metrics.interceptions.total),
      secondaryLabel: labels.per90,
      secondaryValue: formatRate(summary.metrics.interceptions.per90),
      percentile: summary.metrics.interceptions.percentile,
      career: career?.interceptions,
    },
    {
      id: "foulsCommitted",
      label: labels.foulsCommitted,
      primaryValue: String(summary.metrics.foulsCommitted.total),
      secondaryLabel: labels.per90,
      secondaryValue: formatRate(summary.metrics.foulsCommitted.per90),
      percentile: summary.metrics.foulsCommitted.percentile,
      career: career?.foulsCommitted,
    },
  ];

  // Nothing was measured, so nothing is shown as a number: a zero here would read as a player who
  // never shot, when the game simply did not record his shots.
  const shownRows = summary.detailRecorded
    ? rows
    : rows.map((row) => ({
        ...row,
        primaryValue: "-",
        secondaryValue: "-",
        percentile: null,
      }));

  return (
    <Card>
      <CardHeader>{labels.title}</CardHeader>
      <CardBody>
        {!summary.detailRecorded && (
          <p
            id="advanced-stats-not-recorded"
            role="note"
            className="mb-3 text-xs text-gray-500 dark:text-gray-400"
          >
            {labels.detailNotRecorded}
          </p>
        )}
        <ScopeNote summary={summary} t={t} />
        <div
          aria-describedby={summary.detailRecorded ? undefined : "advanced-stats-not-recorded"}
          className="grid grid-cols-1 sm:grid-cols-2 gap-4 sm:auto-rows-fr"
        >
          {shownRows.map((row) => (
            <AdvancedStatCard
              key={row.id}
              label={row.label}
              primaryValue={row.primaryValue}
              secondaryLabel={row.secondaryLabel}
              secondaryValue={row.secondaryValue}
              percentile={row.percentile}
              percentileLabel={labels.percentile}
              percentileUnavailableLabel={labels.percentileUnavailable}
              careerLine={
                row.career === undefined || row.career === null
                  ? null
                  : t("playerProfile.careerLine", { value: row.career })
              }
            />
          ))}
        </div>
      </CardBody>
    </Card>
  );
}
