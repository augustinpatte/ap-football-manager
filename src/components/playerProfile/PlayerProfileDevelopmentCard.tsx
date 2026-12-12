import { useId, useMemo, useState } from "react";

import type { ExportDocument } from "../../lib/exports/exportTable";
import ExportButtons from "../export/ExportButtons";

import type { DevelopmentSample, PlayerDevelopment } from "../../services/playerDevelopmentService";
import { useChartTheme } from "../ui/charts/chartTheme";
import { Badge, Card, CardBody, CardHeader, Checkbox, SegmentedControl, Select } from "../ui";
import { PlayerDevelopmentChart, SERIES_DASHES } from "./PlayerDevelopmentChart";
import {
  DEVELOPMENT_ATTRIBUTE_ORDER,
  type DevelopmentWindow,
  GROUP_SERIES,
  MAX_SERIES,
  type SeriesKey,
  changeOf,
  chartRows,
  readingOf,
  samplesInWindow,
  seriesColours,
  signed,
  trendOf,
} from "./PlayerProfileDevelopment.helpers";
import type { DevelopmentStatus } from "./usePlayerDevelopment";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

const NO_ATTRIBUTE = "";

interface PlayerProfileDevelopmentCardProps {
  /** Named in an export of the readings. */
  playerName: string;
  development: PlayerDevelopment | null;
  status: DevelopmentStatus;
  clubName: (clubId: string) => string;
  formatDate: (date: string) => string;
  formatMonth: (time: number) => string;
  formatValue: (value: number) => string;
  t: TranslateFn;
}

function seriesLabel(key: SeriesKey, t: TranslateFn): string {
  if (key === "ovr") return t("common.ovr");
  if (key.startsWith("attr:")) return t(`common.attributes.${key.slice(5)}`);
  return t(`common.attrGroups.${key}`);
}

function ChangeLine({
  keyName,
  samples,
  t,
  formatDate,
}: {
  keyName: SeriesKey;
  samples: DevelopmentSample[];
  t: TranslateFn;
  formatDate: (date: string) => string;
}) {
  const change = changeOf(samples, keyName);
  if (!change) return null;
  return (
    <li className="text-body text-fg">
      {t("playerProfile.development.change", {
        label: seriesLabel(keyName, t),
        first: change.first,
        latest: change.latest,
        delta: signed(change.delta),
        trend: t(`playerProfile.development.trend.${trendOf(change.delta)}`),
        date: formatDate(change.firstDate),
      })}
    </li>
  );
}

/** The readings of the chosen period, with the chosen series, as the table lists them. */
function developmentExport(
  playerName: string,
  samples: DevelopmentSample[],
  keys: SeriesKey[],
  clubName: (clubId: string) => string,
  formatDate: (date: string) => string,
  t: TranslateFn,
): ExportDocument {
  return {
    title: `${playerName} – ${t("playerProfile.development.title")}`,
    notes: [t("playerProfile.development.gapNote"), t("export.missing")],
    sections: [
      {
        columns: [
          t("playerProfile.development.date"),
          t("analysis.match.club"),
          ...keys.map((key) => seriesLabel(key, t)),
          t("playerProfile.development.seasonMinutes"),
          t("common.value"),
          t("playerProfile.development.ceilingEstimate"),
        ],
        rows: samples.map((sample) => [
          formatDate(sample.date),
          clubName(sample.clubId),
          ...keys.map((key) => readingOf(sample, key)),
          sample.seasonMinutes,
          sample.marketValue,
          sample.assessedCeiling
            ? `${sample.assessedCeiling[0]}–${sample.assessedCeiling[1]}`
            : null,
        ]),
      },
    ],
  };
}

export default function PlayerProfileDevelopmentCard({
  playerName,
  development,
  status,
  clubName,
  formatDate,
  formatMonth,
  formatValue,
  t,
}: PlayerProfileDevelopmentCardProps) {
  const headingId = useId();
  const periodId = useId();
  const seriesId = useId();
  const capNoteId = useId();
  const colours = seriesColours(useChartTheme());
  const [period, setPeriod] = useState<DevelopmentWindow>("all");
  const [groups, setGroups] = useState<SeriesKey[]>(["ovr"]);
  const [attribute, setAttribute] = useState<string>(NO_ATTRIBUTE);

  const samples = useMemo(
    () => samplesInWindow(development?.samples ?? [], period),
    [development, period],
  );
  const keys: SeriesKey[] = useMemo(
    () => [...groups, ...(attribute ? [`attr:${attribute}` as SeriesKey] : [])],
    [groups, attribute],
  );
  const rows = useMemo(() => chartRows(samples, keys), [samples, keys]);

  if (status === "ready" && !development) return null;

  const latest = samples[samples.length - 1];
  const loan = latest?.onLoan ? clubName(latest.clubId) : "";
  const atCap = keys.length >= MAX_SERIES;

  function toggleGroup(key: SeriesKey) {
    setGroups((current) =>
      current.includes(key) ? current.filter((k) => k !== key) : [...current, key],
    );
  }

  return (
    <Card>
      <CardHeader>
        <span id={headingId}>{t("playerProfile.development.title")}</span>
      </CardHeader>
      <CardBody>
        {status === "loading" && (
          <p role="status" className="text-caption text-fg-muted">
            {t("playerProfile.development.loading")}
          </p>
        )}
        {status === "failed" && (
          <p role="alert" className="text-caption text-danger">
            {t("playerProfile.development.failed")}
          </p>
        )}
        {development && (
          <>
            <p className="mb-3 text-caption text-fg-muted">
              {development.trackingSince
                ? t("playerProfile.development.coverage", {
                    date: formatDate(development.trackingSince),
                  })
                : t("playerProfile.development.coverageNone")}
            </p>
            {development.samples.length === 0 ? (
              <p className="text-caption text-fg-muted">
                {development.ownedNow
                  ? t("playerProfile.development.noReadings")
                  : t("playerProfile.development.notOwned")}
              </p>
            ) : (
              <>
                <div className="mb-3 flex flex-wrap items-center gap-x-6 gap-y-3">
                  <div className="flex flex-wrap items-center gap-3">
                    <span id={periodId} className="text-caption font-semibold text-fg-muted">
                      {t("playerProfile.development.period")}
                    </span>
                    <SegmentedControl
                      labelledBy={periodId}
                      options={[
                        { value: "all", label: t("playerProfile.development.window.all") },
                        { value: "year", label: t("playerProfile.development.window.year") },
                      ]}
                      value={period}
                      onChange={setPeriod}
                    />
                  </div>
                  <fieldset className="m-0 flex flex-wrap items-center gap-x-4 gap-y-2 border-0 p-0">
                    <legend id={seriesId} className="mb-1 text-caption font-semibold text-fg-muted">
                      {t("playerProfile.development.series")}
                    </legend>
                    {GROUP_SERIES.map((key) => (
                      // The primitive wraps its own input in a label, so this one is named by `id`
                      // and `htmlFor` (nested labels leave the input without a name in a browser).
                      <div key={key} className="flex items-center gap-2 text-body text-fg">
                        <Checkbox
                          id={`${seriesId}-${key}`}
                          checked={groups.includes(key)}
                          disabled={!groups.includes(key) && atCap}
                          aria-describedby={atCap ? capNoteId : undefined}
                          onChange={() => toggleGroup(key)}
                        />
                        <label htmlFor={`${seriesId}-${key}`}>{seriesLabel(key, t)}</label>
                      </div>
                    ))}
                    <Select
                      selectSize="sm"
                      aria-label={t("playerProfile.development.addAttribute")}
                      aria-describedby={atCap ? capNoteId : undefined}
                      value={attribute}
                      onChange={(event) => setAttribute(event.target.value)}
                    >
                      <option value={NO_ATTRIBUTE}>
                        {t("playerProfile.development.noAttribute")}
                      </option>
                      {DEVELOPMENT_ATTRIBUTE_ORDER.map((name) => (
                        <option key={name} value={name} disabled={atCap && attribute !== name}>
                          {t(`common.attributes.${name}`)}
                        </option>
                      ))}
                    </Select>
                  </fieldset>
                </div>
                {atCap && (
                  <p id={capNoteId} className="mb-3 text-caption text-fg-muted">
                    {t("playerProfile.development.seriesLimit", { max: MAX_SERIES })}
                  </p>
                )}

                <div className="mb-3">
                  <ExportButtons
                    build={() =>
                      developmentExport(playerName, samples, keys, clubName, formatDate, t)
                    }
                  />
                </div>

                {samples.length < 2 ? (
                  <p className="text-caption text-fg-muted">
                    {t("playerProfile.development.oneReading")}
                  </p>
                ) : (
                  <>
                    <ul
                      aria-label={t("playerProfile.development.changes")}
                      className="mb-3 space-y-1"
                    >
                      {keys.map((key) => (
                        <ChangeLine
                          key={key}
                          keyName={key}
                          samples={samples}
                          t={t}
                          formatDate={formatDate}
                        />
                      ))}
                    </ul>
                    <ul className="mb-2 flex flex-wrap gap-x-4 gap-y-1" aria-hidden="true">
                      {keys.map((key, index) => (
                        <li
                          key={key}
                          className="flex items-center gap-2 text-caption text-fg-muted"
                        >
                          <svg width="28" height="8" aria-hidden="true">
                            <line
                              x1="0"
                              y1="4"
                              x2="28"
                              y2="4"
                              stroke={colours[index % colours.length]}
                              strokeWidth="2"
                              strokeDasharray={SERIES_DASHES[index % SERIES_DASHES.length]}
                            />
                          </svg>
                          {seriesLabel(key, t)}
                        </li>
                      ))}
                    </ul>
                    <PlayerDevelopmentChart
                      rows={rows}
                      keys={keys}
                      labelOf={(key) => seriesLabel(key, t)}
                      formatMonth={formatMonth}
                      description={t("playerProfile.development.chartDescription", {
                        labels: keys.map((key) => seriesLabel(key, t)).join(", "),
                      })}
                    />
                    <p className="mt-1 text-caption text-fg-muted">
                      {t("playerProfile.development.gapNote")}
                    </p>
                  </>
                )}

                {latest && (
                  <dl className="mt-4 grid grid-cols-1 gap-x-6 gap-y-2 text-body @md:grid-cols-2">
                    <div>
                      <dt className="text-caption text-fg-muted">
                        {t("playerProfile.development.seasonMinutes")}
                      </dt>
                      <dd className="tabular-nums text-fg">
                        {t("playerProfile.development.minutesIn", {
                          minutes: latest.seasonMinutes,
                          apps: latest.seasonAppearances,
                        })}
                      </dd>
                    </div>
                    <div>
                      <dt className="text-caption text-fg-muted">{t("common.value")}</dt>
                      <dd className="tabular-nums text-fg">{formatValue(latest.marketValue)}</dd>
                    </div>
                    {latest.seasonInjuredDays > 0 && (
                      <div>
                        <dt className="text-caption text-fg-muted">
                          {t("playerProfile.development.injuredDays")}
                        </dt>
                        <dd className="tabular-nums text-fg">{latest.seasonInjuredDays}</dd>
                      </div>
                    )}
                    {latest.assessedCeiling && (
                      <div>
                        <dt className="text-caption text-fg-muted">
                          {t("playerProfile.development.ceilingEstimate")}
                        </dt>
                        <dd className="tabular-nums text-fg">
                          {t("playerProfile.development.ceilingBand", {
                            low: latest.assessedCeiling[0],
                            high: latest.assessedCeiling[1],
                            date: formatDate(latest.date),
                          })}
                        </dd>
                      </div>
                    )}
                    <div className="flex flex-wrap items-center gap-2">
                      {latest.youth && <Badge>{t("playerProfile.development.academy")}</Badge>}
                      {loan && (
                        <Badge>{t("playerProfile.development.onLoan", { club: loan })}</Badge>
                      )}
                    </div>
                  </dl>
                )}

                <details className="mt-4">
                  <summary className="cursor-pointer rounded-sm text-caption font-semibold text-fg focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page">
                    {t("playerProfile.development.tableSummary")}
                  </summary>
                  <section
                    aria-label={t("playerProfile.development.tableCaption")}
                    // Focusable so a keyboard user can scroll a table wider than the card.
                    // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable region must take focus
                    tabIndex={0}
                    className="mt-2 overflow-x-auto rounded-sm focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page"
                  >
                    <table className="w-full text-caption">
                      <caption className="sr-only">
                        {t("playerProfile.development.tableCaption")}
                      </caption>
                      <thead>
                        <tr className="border-b border-line text-fg-muted">
                          <th scope="col" className="pb-2 pr-4 text-left font-bold">
                            {t("playerProfile.development.date")}
                          </th>
                          {keys.map((key) => (
                            <th key={key} scope="col" className="pb-2 pr-4 text-right font-bold">
                              {seriesLabel(key, t)}
                            </th>
                          ))}
                          <th scope="col" className="pb-2 text-right font-bold">
                            {t("playerProfile.development.seasonMinutes")}
                          </th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-line">
                        {[...samples].reverse().map((sample) => (
                          <tr key={`${sample.date}-${sample.kind}`}>
                            <th
                              scope="row"
                              className="py-1 pr-4 text-left font-normal text-fg-muted"
                            >
                              {formatDate(sample.date)}
                              {/* A new stint with the club: the chart breaks here, so the table says it too. */}
                              {sample.kind === "arrival" && (
                                <span className="ml-2 font-semibold text-fg">
                                  {t("playerProfile.development.arrivalMarker")}
                                </span>
                              )}
                            </th>
                            {keys.map((key) => (
                              <td key={key} className="py-1 pr-4 text-right tabular-nums text-fg">
                                {readingOf(sample, key)}
                              </td>
                            ))}
                            <td className="py-1 text-right tabular-nums text-fg">
                              {sample.seasonMinutes}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </section>
                </details>
              </>
            )}
          </>
        )}
      </CardBody>
    </Card>
  );
}
