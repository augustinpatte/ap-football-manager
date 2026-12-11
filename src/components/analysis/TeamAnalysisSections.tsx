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

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

export interface AnalysisContext {
  analysis: TeamAnalysis;
  t: TranslateFn;
  clubName: (clubId: string) => string;
  formatDate: (date: string) => string;
  onSelectTeam?: (clubId: string) => void;
}

const TH = "pb-2 pr-4 text-left font-bold";
const TD = "py-1 pr-4 tabular-nums text-fg";

function Table({ caption, children }: { caption: string; children: React.ReactNode }) {
  return (
    <section
      aria-label={caption}
      // Focusable so a keyboard user can scroll a table wider than the card.
      // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable region must take focus
      tabIndex={0}
      className="overflow-x-auto rounded-sm focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page"
    >
      <table className="w-full text-caption">
        <caption className="sr-only">{caption}</caption>
        {children}
      </table>
    </section>
  );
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
  ];
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1 text-body">
      {rows.map(([key, value]) => (
        <div key={key} className="contents">
          <dt className="text-fg-muted">{t(`analysis.detail.${key}`)}</dt>
          <dd className="tabular-nums text-fg">{value ?? t("analysis.notMeasured")}</dd>
        </div>
      ))}
    </dl>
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
      </CardBody>
    </Card>
  );
}

function TrendChart({ points, ctx }: { points: TrendPoint[]; ctx: AnalysisContext }) {
  const theme = useChartTheme();
  const { t } = ctx;
  return (
    <ChartContainer height={180}>
      <div role="img" aria-label={t("analysis.trend.chartDescription")} className="h-full w-full">
        <ResponsiveContainer width="100%" height="100%">
          <LineChart data={points} margin={{ top: 8, right: 12, bottom: 0, left: -8 }}>
            <CartesianGrid strokeDasharray="3 3" stroke={theme.gridColor} vertical={false} />
            <XAxis
              dataKey="date"
              tickFormatter={ctx.formatDate}
              tick={{ fill: theme.axisColor, fontSize: 12 }}
              axisLine={{ stroke: theme.gridColor }}
              tickLine={false}
              minTickGap={32}
            />
            <YAxis
              allowDecimals
              tick={{ fill: theme.axisColor, fontSize: 12 }}
              axisLine={false}
              tickLine={false}
              width={32}
            />
            <Tooltip
              contentStyle={{
                backgroundColor: theme.tooltipBg,
                border: `1px solid ${theme.tooltipBorder}`,
                borderRadius: 8,
                fontSize: 12,
                color: theme.tooltipText,
              }}
              labelFormatter={(date) => ctx.formatDate(String(date))}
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
                          {ctx.formatDate(point.date)}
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
  const { t } = ctx;
  const opponent = ctx.clubName(match.opponentId);
  return (
    <tr>
      <th scope="row" className="py-1 pr-4 text-left font-normal text-fg-muted">
        {ctx.formatDate(match.date)}
      </th>
      <td className={TD}>
        {ctx.onSelectTeam ? (
          <button
            type="button"
            onClick={() => ctx.onSelectTeam?.(match.opponentId)}
            className="rounded-sm text-left underline-offset-2 hover:underline focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page"
          >
            {opponent}
          </button>
        ) : (
          opponent
        )}
      </td>
      <td className={TD}>
        {t(match.home ? "analysis.venue.homeShort" : "analysis.venue.awayShort")}
      </td>
      <td className={TD}>
        <Badge>{t(`analysis.outcome.${match.outcome}`)}</Badge>{" "}
        {`${match.goalsFor}–${match.goalsAgainst}`}
      </td>
      <td className={TD}>{t(`analysis.kind.${match.competition}`)}</td>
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
          <thead>
            <tr className="border-b border-line text-fg-muted">
              {["date", "opponent", "venue", "result", "competition", "shots", "possession"].map(
                (column) => (
                  <th key={column} scope="col" className={TH}>
                    {t(`analysis.matches.${column}`)}
                  </th>
                ),
              )}
            </tr>
          </thead>
          <tbody className="divide-y divide-line">
            {analysis.matches.map((match) => (
              <MatchLine key={match.fixtureId} ctx={ctx} match={match} />
            ))}
          </tbody>
        </Table>
      </CardBody>
    </Card>
  );
}
