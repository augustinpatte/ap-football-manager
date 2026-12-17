import {
  CartesianGrid,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type {
  Detail,
  MatchRow,
  NoStanding,
  Summary,
  TeamAnalysis,
  TrendPoint,
} from "../../services/teamAnalysisService";
import { Badge, Card, CardBody, CardHeader } from "../ui";
import { ChartContainer } from "../ui/charts/ChartContainer";
import { useChartTheme } from "../ui/charts/chartTheme";
import { figure, percent, rankValue, ratioPercent } from "./analysis.helpers";
import { type AnalysisNames, DataTable as Table, FOCUS, HeadRow, LinkName, TD, TH } from "./shared";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

export interface AnalysisContext {
  analysis: TeamAnalysis;
  t: TranslateFn;
  names: AnalysisNames;
  onSelectTeam?: (clubId: string) => void;
  onOpenMatch: (fixtureId: string) => void;
}

export function ResultsCard({ ctx, summary }: { ctx: AnalysisContext; summary: Summary }) {
  const { t } = ctx;
  return (
    <Card>
      <CardHeader>{t("analysis.results.title")}</CardHeader>
      <CardBody>
        <ul className="space-y-1 text-body text-fg">
          <li className="text-lead font-heading font-bold">
            {t("analysis.results.record", {
              wins: summary.wins,
              draws: summary.draws,
              losses: summary.losses,
              played: summary.played,
            })}
          </li>
          <li>
            {t("analysis.results.goals", {
              goalsFor: summary.goalsFor,
              goalsAgainst: summary.goalsAgainst,
              forPer: summary.goalsForPerMatch === null ? "–" : figure(summary.goalsForPerMatch),
              againstPer:
                summary.goalsAgainstPerMatch === null ? "–" : figure(summary.goalsAgainstPerMatch),
            })}
          </li>
          <li>{t("analysis.results.cleanSheets", { count: summary.cleanSheets })}</li>
          <li>
            {summary.leaguePlayed > 0 && summary.pointsPerLeagueMatch !== null
              ? t("analysis.results.leaguePoints", {
                  points: summary.leaguePoints,
                  played: summary.leaguePlayed,
                  perMatch: figure(summary.pointsPerLeagueMatch),
                })
              : t("analysis.results.noLeaguePoints")}
          </li>
        </ul>
      </CardBody>
    </Card>
  );
}

function DetailRows({ detail, t }: { detail: Detail; t: TranslateFn }) {
  const rows: Array<[string, string | null]> = [
    ["shotsPerMatch", detail.shotsPerMatch === null ? null : figure(detail.shotsPerMatch)],
    ["conversion", detail.conversion === null ? null : ratioPercent(detail.conversion)],
    ["accuracy", detail.accuracy === null ? null : ratioPercent(detail.accuracy)],
    ["possession", detail.possession === null ? null : percent(detail.possession)],
    ["passAccuracy", detail.passAccuracy === null ? null : percent(detail.passAccuracy)],
    ["tacklesPerMatch", detail.tacklesPerMatch === null ? null : figure(detail.tacklesPerMatch)],
    [
      "interceptionsPerMatch",
      detail.interceptionsPerMatch === null ? null : figure(detail.interceptionsPerMatch),
    ],
  ];
  return (
    <>
      <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1 text-body">
        {rows.map(([key, value]) => (
          <div key={key} className="contents">
            <dt className="text-fg-muted">{t(`analysis.detail.${key}`)}</dt>
            <dd className="tabular-nums text-fg">{value ?? t("analysis.notMeasured")}</dd>
          </div>
        ))}
      </dl>
      {(detail.passSplit ?? []).length > 1 ? (
        <ul
          role="list"
          aria-label={t("analysis.detail.passSplit.title")}
          className="mt-2 grid gap-1 text-body"
        >
          {(detail.passSplit ?? []).map((split) => (
            <li key={split.family} className="tabular-nums text-fg">
              {t(`analysis.detail.passSplit.${split.family}`, {
                matches: split.matches,
                perMatch: split.perMatch === null ? "–" : figure(split.perMatch),
                accuracy: split.accuracy === null ? "–" : percent(split.accuracy),
              })}
            </li>
          ))}
        </ul>
      ) : null}
      <p className="mt-2 text-caption text-fg-muted">{t("analysis.passNote")}</p>
    </>
  );
}

export function DetailCard({ ctx, summary }: { ctx: AnalysisContext; summary: Summary }) {
  const { t } = ctx;
  const measured = summary.detail.measuredMatches;
  return (
    <Card>
      <CardHeader>{t("analysis.detail.title")}</CardHeader>
      <CardBody>
        {measured === 0 ? (
          <p role="note" className="text-caption text-fg-muted">
            {t("analysis.detail.none")}
          </p>
        ) : (
          <>
            <DetailRows detail={summary.detail} t={t} />
            <p role="note" className="mt-2 text-caption text-fg-muted">
              {t("analysis.detail.coverage", { measured, played: summary.played })}
            </p>
          </>
        )}
      </CardBody>
    </Card>
  );
}

export function SplitCard({ ctx }: { ctx: AnalysisContext }) {
  const { t, analysis } = ctx;
  const sides: Array<[string, Summary]> = [
    ["home", analysis.home],
    ["away", analysis.away],
  ];
  return (
    <Card>
      <CardHeader>{t("analysis.split.title")}</CardHeader>
      <CardBody>
        <Table caption={t("analysis.split.title")}>
          <thead>
            <tr className="border-b border-line text-fg-muted">
              <th scope="col" className={TH}>
                {t("analysis.venue.label")}
              </th>
              <th scope="col" className={TH}>
                {t("analysis.split.played")}
              </th>
              <th scope="col" className={TH}>
                {t("analysis.split.record")}
              </th>
              <th scope="col" className={TH}>
                {t("analysis.split.goals")}
              </th>
            </tr>
          </thead>
          <tbody className="divide-y divide-line">
            {sides.map(([key, s]) => (
              <tr key={key}>
                <th scope="row" className="py-1 pr-4 text-left font-normal text-fg-muted">
                  {t(`analysis.venue.${key}`)}
                </th>
                <td className={TD}>{s.played}</td>
                <td className={TD}>{`${s.wins}-${s.draws}-${s.losses}`}</td>
                <td className={TD}>{`${s.goalsFor}–${s.goalsAgainst}`}</td>
              </tr>
            ))}
          </tbody>
        </Table>
      </CardBody>
    </Card>
  );
}

function reasonKey(reason: NoStanding): string {
  return `analysis.standing.no.${reason}`;
}

export function StandingCard({ ctx }: { ctx: AnalysisContext }) {
  const { t, analysis } = ctx;
  const { standing, noStanding } = analysis;
  return (
    <Card>
      <CardHeader>{t("analysis.standing.title")}</CardHeader>
      <CardBody>
        {standing && standing.ranks.length > 0 ? (
          <>
            <Table caption={t("analysis.standing.title")}>
              <thead>
                <tr className="border-b border-line text-fg-muted">
                  <th scope="col" className={TH}>
                    {t("analysis.standing.figure")}
                  </th>
                  <th scope="col" className={TH}>
                    {t("analysis.standing.value")}
                  </th>
                  <th scope="col" className={TH}>
                    {t("analysis.standing.rank")}
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-line">
                {standing.ranks.map((rank) => (
                  <tr key={rank.metric}>
                    <th scope="row" className="py-1 pr-4 text-left font-normal text-fg-muted">
                      {t(`analysis.standing.metric.${rank.metric}`)}
                    </th>
                    <td className={TD}>{rankValue(rank)}</td>
                    <td className={TD}>
                      {t("analysis.standing.of", { rank: rank.rank, of: rank.of })}
                    </td>
                  </tr>
                ))}
              </tbody>
            </Table>
            <p role="note" className="mt-2 text-caption text-fg-muted">
              {standing.cohort.worldwide
                ? t("analysis.standing.worldwide", {
                    kind: t(`analysis.competition.${standing.cohort.kind}`),
                  })
                : t("analysis.standing.within", {
                    competition: ctx.names.competition(standing.cohort.competitionId),
                  })}{" "}
              {t("analysis.standing.cohort", { min: standing.minMatches })}
            </p>
          </>
        ) : (
          <p role="note" className="text-caption text-fg-muted">
            {noStanding
              ? t(reasonKey(noStanding), { min: 5 })
              : t(reasonKey("tooFewMatches"), { min: 5 })}
          </p>
        )}
        {analysis.unidentifiedMatches > 0 && (
          <p role="note" className="mt-2 text-caption text-fg-muted">
            {t("analysis.standing.unidentified", { count: analysis.unidentifiedMatches })}
          </p>
        )}
      </CardBody>
    </Card>
  );
}

function TrendChart({ points, ctx }: { points: TrendPoint[]; ctx: AnalysisContext }) {
  const theme = useChartTheme();
  const { t } = ctx;
  return (
    <ChartContainer height={180}>
      {/* The axis and tooltip text inherit this size. */}
      <div
        role="img"
        aria-label={t("analysis.trend.chartDescription")}
        className="h-full w-full text-caption"
      >
        <ResponsiveContainer width="100%" height="100%">
          <LineChart data={points} margin={{ top: 8, right: 12, bottom: 0, left: -8 }}>
            <CartesianGrid strokeDasharray="3 3" stroke={theme.gridColor} vertical={false} />
            <XAxis
              dataKey="date"
              tickFormatter={ctx.names.date}
              tick={{ fill: theme.axisColor }}
              axisLine={{ stroke: theme.gridColor }}
              tickLine={false}
              minTickGap={32}
            />
            <YAxis
              allowDecimals
              tick={{ fill: theme.axisColor }}
              axisLine={false}
              tickLine={false}
              width={32}
            />
            <Tooltip
              contentStyle={{
                backgroundColor: theme.tooltipBg,
                border: `1px solid ${theme.tooltipBorder}`,
                borderRadius: 8,
                color: theme.tooltipText,
              }}
              labelFormatter={(date) => ctx.names.date(String(date))}
              formatter={(value, name) => [String(value), t(`analysis.trend.${String(name)}`)]}
            />
            <Line
              type="linear"
              dataKey="goalsFor"
              stroke={theme.primary}
              strokeWidth={2}
              dot={{ r: 3 }}
              isAnimationActive={false}
            />
            <Line
              type="linear"
              dataKey="goalsAgainst"
              stroke={theme.secondary}
              strokeWidth={2}
              strokeDasharray="6 3"
              dot={{ r: 3 }}
              isAnimationActive={false}
            />
          </LineChart>
        </ResponsiveContainer>
      </div>
    </ChartContainer>
  );
}

export function TrendCard({ ctx }: { ctx: AnalysisContext }) {
  const { t, analysis } = ctx;
  // The legend's swatches are drawn in the colours of the lines they name.
  const theme = useChartTheme();
  const points = analysis.trend;
  return (
    <Card>
      <CardHeader>{t("analysis.trend.title")}</CardHeader>
      <CardBody>
        {points.length === 0 ? (
          <p role="note" className="text-caption text-fg-muted">
            {t("analysis.trend.empty")}
          </p>
        ) : (
          <>
            <TrendChart points={points} ctx={ctx} />
            <ul className="mt-1 flex flex-wrap gap-x-4 text-caption text-fg-muted">
              {(["goalsFor", "goalsAgainst"] as const).map((series) => (
                <li key={series} className="flex items-center gap-2">
                  <svg
                    width="28"
                    height="8"
                    aria-hidden="true"
                    style={{ color: series === "goalsFor" ? theme.primary : theme.secondary }}
                  >
                    <line
                      x1="0"
                      y1="4"
                      x2="28"
                      y2="4"
                      stroke="currentColor"
                      strokeWidth="2"
                      strokeDasharray={series === "goalsFor" ? undefined : "6 3"}
                    />
                  </svg>
                  {t(`analysis.trend.${series}`)}
                </li>
              ))}
            </ul>
            <details className="mt-3">
              <summary className="cursor-pointer rounded-sm text-caption font-semibold text-fg focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page">
                {t("analysis.trend.tableSummary")}
              </summary>
              <div className="mt-2">
                <Table caption={t("analysis.trend.title")}>
                  <thead>
                    <tr className="border-b border-line text-fg-muted">
                      {["date", "goalsFor", "goalsAgainst", "points", "shots"].map((column) => (
                        <th key={column} scope="col" className={TH}>
                          {t(`analysis.trend.${column}`)}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-line">
                    {[...points].reverse().map((point) => (
                      <tr key={point.date}>
                        <th scope="row" className="py-1 pr-4 text-left font-normal text-fg-muted">
                          {ctx.names.date(point.date)}
                        </th>
                        <td className={TD}>{figure(point.goalsFor)}</td>
                        <td className={TD}>{figure(point.goalsAgainst)}</td>
                        <td className={TD}>
                          {point.points === null
                            ? t("analysis.notApplicable")
                            : figure(point.points)}
                        </td>
                        <td className={TD}>
                          {point.shots === null ? t("analysis.notMeasured") : figure(point.shots)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </Table>
              </div>
            </details>
          </>
        )}
      </CardBody>
    </Card>
  );
}

function MatchLine({ ctx, match }: { ctx: AnalysisContext; match: MatchRow }) {
  const { t, names } = ctx;
  const opponent = names.club(match.opponentId);
  const select = ctx.onSelectTeam;
  return (
    <tr>
      <th scope="row" className="py-1 pr-4 text-left font-normal text-fg-muted">
        {names.date(match.date)}
      </th>
      <td className={TD}>
        <LinkName onClick={select ? () => select(match.opponentId) : undefined}>
          {opponent}
        </LinkName>
      </td>
      <td className={TD}>
        {t(match.home ? "analysis.venue.homeShort" : "analysis.venue.awayShort")}
      </td>
      <td className={TD}>
        <button
          type="button"
          onClick={() => ctx.onOpenMatch(match.fixtureId)}
          aria-label={t("analysis.matches.openReport", {
            // The visible words come first in the name, so a voice command finds the button.
            outcome: t(`analysis.outcome.${match.outcome}`),
            opponent,
            date: names.date(match.date),
            score: `${match.goalsFor}–${match.goalsAgainst}`,
          })}
          className={`rounded-sm underline underline-offset-2 ${FOCUS}`}
        >
          <Badge>{t(`analysis.outcome.${match.outcome}`)}</Badge>{" "}
          {`${match.goalsFor}–${match.goalsAgainst}`}
        </button>
      </td>
      <td className={TD}>
        {match.competitionId
          ? names.competition(match.competitionId)
          : t(`analysis.kind.${match.competition}`)}
      </td>
      <td className={TD}>{match.shots === null ? t("analysis.notMeasured") : match.shots}</td>
      <td className={TD}>
        {match.possession === null ? t("analysis.notMeasured") : `${match.possession}%`}
      </td>
    </tr>
  );
}

export function MatchesCard({ ctx }: { ctx: AnalysisContext }) {
  const { t, analysis } = ctx;
  return (
    <Card>
      <CardHeader>{t("analysis.matches.title")}</CardHeader>
      <CardBody>
        <Table caption={t("analysis.matches.title")}>
          <HeadRow
            labels={[
              "date",
              "opponent",
              "venue",
              "result",
              "competition",
              "shots",
              "possession",
            ].map((column) => t(`analysis.matches.${column}`))}
          />
          <tbody className="divide-y divide-line">
            {analysis.matches.map((match) => (
              <MatchLine key={match.fixtureId} ctx={ctx} match={match} />
            ))}
          </tbody>
        </Table>
        <p role="note" className="mt-2 text-caption text-fg-muted">
          {t("analysis.matches.shown", {
            shown: analysis.matches.length,
            played: analysis.summary.played,
          })}
        </p>
      </CardBody>
    </Card>
  );
}
