import { useState } from "react";

import type { ClubFigures, Standing } from "../../services/teamAnalysisService";
import { Card, CardBody, CardHeader } from "../ui";
import { figure, percent } from "./analysis.helpers";
import { type AnalysisNames, DataTable, FOCUS, LinkName, ROW_HEAD, TD, TH } from "./shared";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

interface Column {
  key: string;
  value: (club: ClubFigures) => number | null;
  format: (value: number) => string;
  /** Lower is better: sorted smallest first. */
  lower?: boolean;
}

const COLUMNS: Column[] = [
  { key: "played", value: (c) => c.summary.played, format: figure },
  { key: "points", value: (c) => c.summary.pointsPerLeagueMatch, format: figure },
  { key: "goalsFor", value: (c) => c.summary.goalsForPerMatch, format: figure },
  {
    key: "goalsAgainst",
    value: (c) => c.summary.goalsAgainstPerMatch,
    format: figure,
    lower: true,
  },
  { key: "shots", value: (c) => c.summary.detail.shotsPerMatch, format: figure },
  { key: "possession", value: (c) => c.summary.detail.possession, format: percent },
  { key: "passAccuracy", value: (c) => c.summary.detail.passAccuracy, format: percent },
];

/** Best first on the column, clubs without the figure last, ties by club id. */
function sorted(clubs: ClubFigures[], column: Column): ClubFigures[] {
  return [...clubs].sort((a, b) => {
    const [x, y] = [column.value(a), column.value(b)];
    if (x === null || y === null) return Number(x === null) - Number(y === null);
    return (column.lower ? x - y : y - x) || a.teamId.localeCompare(b.teamId);
  });
}

interface CardProps {
  standing: Standing;
  teamId: string;
  names: AnalysisNames;
  t: TranslateFn;
  onSelectTeam?: (clubId: string) => void;
}

/** Every compared club of the competition, ordered by the figure the reader picks. */
export function RankingsCard({ standing, teamId, names, t, onSelectTeam }: CardProps) {
  const [sortKey, setSortKey] = useState("points");
  const column = COLUMNS.find((c) => c.key === sortKey) ?? COLUMNS[1];
  return (
    <Card>
      <CardHeader>{t("analysis.rankings.title")}</CardHeader>
      <CardBody>
        <DataTable caption={t("analysis.rankings.title")}>
          <thead>
            <tr className="border-b border-line text-fg-muted">
              <th scope="col" className={TH}>
                {t("analysis.rankings.club")}
              </th>
              {COLUMNS.map((c) => (
                <th
                  key={c.key}
                  scope="col"
                  aria-sort={c.key === sortKey ? (c.lower ? "ascending" : "descending") : undefined}
                  className={TH}
                >
                  <button
                    type="button"
                    onClick={() => setSortKey(c.key)}
                    className={`rounded-sm text-left font-bold hover:underline ${FOCUS}`}
                  >
                    {t(`analysis.rankings.${c.key}`)}
                    <span aria-hidden="true">
                      {c.key === sortKey ? (c.lower ? " ▲" : " ▼") : ""}
                    </span>
                  </button>
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="divide-y divide-line">
            {sorted(standing.clubs, column).map((club) => (
              <tr key={club.teamId} className={club.teamId === teamId ? "bg-sunken" : undefined}>
                <th scope="row" className={ROW_HEAD}>
                  <LinkName onClick={onSelectTeam ? () => onSelectTeam(club.teamId) : undefined}>
                    <span className={club.teamId === teamId ? "font-bold text-fg" : undefined}>
                      {names.club(club.teamId)}
                    </span>
                  </LinkName>
                </th>
                {COLUMNS.map((c) => {
                  const value = c.value(club);
                  return (
                    <td key={c.key} className={TD}>
                      {value === null ? t("analysis.notMeasured") : c.format(value)}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </DataTable>
        <p role="note" className="mt-2 text-caption text-fg-muted">
          {t("analysis.standing.cohort", { min: standing.minMatches })}
        </p>
      </CardBody>
    </Card>
  );
}

const WIDTH = 360;
const HEIGHT = 240;
const PAD = 36;

function scale(values: number[], from: number, to: number) {
  const low = Math.min(...values);
  const high = Math.max(...values);
  const span = high - low || 1;
  return {
    low,
    high,
    at: (value: number) => from + ((value - low) / span) * (to - from),
  };
}

/**
 * Shot volume against goals, one point a club, over measured matches only. The point of the club
 * analysed is larger, outlined and labelled, so colour is not the only way to find it. The same
 * figures are in the table below the plot.
 */
export function ScatterCard({ standing, teamId, names, t }: CardProps) {
  const points = standing.clubs.flatMap((club) => {
    const { shotsPerMatch, goalsPerMeasuredMatch, measuredMatches } = club.summary.detail;
    return shotsPerMatch === null ||
      goalsPerMeasuredMatch === null ||
      measuredMatches < standing.minMatches
      ? []
      : [{ id: club.teamId, x: shotsPerMatch, y: goalsPerMeasuredMatch, measuredMatches }];
  });
  if (points.length < 3) {
    return (
      <Card>
        <CardHeader>{t("analysis.scatter.title")}</CardHeader>
        <CardBody>
          <p role="note" className="text-caption text-fg-muted">
            {t("analysis.scatter.empty")}
          </p>
        </CardBody>
      </Card>
    );
  }
  const x = scale(
    points.map((p) => p.x),
    PAD,
    WIDTH - 12,
  );
  const y = scale(
    points.map((p) => p.y),
    HEIGHT - PAD,
    12,
  );
  const ours = points.find((p) => p.id === teamId);
  return (
    <Card>
      <CardHeader>{t("analysis.scatter.title")}</CardHeader>
      <CardBody>
        <svg
          viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
          role="img"
          aria-label={t("analysis.scatter.description", { count: points.length })}
          className="h-auto w-full max-w-xl text-fg-muted"
        >
          <line
            x1={PAD}
            y1={HEIGHT - PAD}
            x2={WIDTH - 12}
            y2={HEIGHT - PAD}
            stroke="currentColor"
          />
          <line x1={PAD} y1={12} x2={PAD} y2={HEIGHT - PAD} stroke="currentColor" />
          {[x.low, x.high].map((value) => (
            <text
              key={`x${value}`}
              x={x.at(value)}
              y={HEIGHT - PAD + 14}
              textAnchor="middle"
              className="fill-current text-caption"
            >
              {figure(value)}
            </text>
          ))}
          {[y.low, y.high].map((value) => (
            <text
              key={`y${value}`}
              x={PAD - 6}
              y={y.at(value) + 4}
              textAnchor="end"
              className="fill-current text-caption"
            >
              {figure(value)}
            </text>
          ))}
          <text
            x={WIDTH / 2}
            y={HEIGHT - 4}
            textAnchor="middle"
            className="fill-current text-caption"
          >
            {t("analysis.scatter.xAxis")}
          </text>
          <text
            transform={`translate(10 ${HEIGHT / 2}) rotate(-90)`}
            textAnchor="middle"
            className="fill-current text-caption"
          >
            {t("analysis.scatter.yAxis")}
          </text>
          {points
            .filter((p) => p.id !== teamId)
            .map((p) => (
              <circle key={p.id} cx={x.at(p.x)} cy={y.at(p.y)} r={3.5} className="fill-current">
                <title>{`${names.club(p.id)}: ${figure(p.x)} / ${figure(p.y)}`}</title>
              </circle>
            ))}
          {ours && (
            <g className="text-fg">
              <rect
                x={x.at(ours.x) - 6}
                y={y.at(ours.y) - 6}
                width={12}
                height={12}
                className="fill-info-solid stroke-current"
                strokeWidth={1.5}
              >
                <title>{`${names.club(ours.id)}: ${figure(ours.x)} / ${figure(ours.y)}`}</title>
              </rect>
              <text
                x={x.at(ours.x) + (ours.x > (x.low + x.high) / 2 ? -10 : 10)}
                // A club at the top of the plot has its name under the point, inside the drawing.
                y={y.at(ours.y) < 24 ? y.at(ours.y) + 18 : y.at(ours.y) - 9}
                textAnchor={ours.x > (x.low + x.high) / 2 ? "end" : "start"}
                className="fill-current text-caption font-bold"
              >
                {names.club(ours.id)}
              </text>
            </g>
          )}
        </svg>
        <details className="mt-2">
          <summary
            className={`cursor-pointer rounded-sm text-caption font-semibold text-fg ${FOCUS}`}
          >
            {t("analysis.scatter.tableSummary")}
          </summary>
          <div className="mt-2">
            <DataTable caption={t("analysis.scatter.title")}>
              <thead>
                <tr className="border-b border-line text-fg-muted">
                  {["club", "xAxis", "yAxis", "measured"].map((column) => (
                    <th key={column} scope="col" className={TH}>
                      {t(`analysis.scatter.${column}`)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-line">
                {[...points]
                  .sort((a, b) => b.x - a.x || a.id.localeCompare(b.id))
                  .map((p) => (
                    <tr key={p.id}>
                      <th scope="row" className={ROW_HEAD}>
                        {names.club(p.id)}
                      </th>
                      <td className={TD}>{figure(p.x)}</td>
                      <td className={TD}>{figure(p.y)}</td>
                      <td className={TD}>{p.measuredMatches}</td>
                    </tr>
                  ))}
              </tbody>
            </DataTable>
          </div>
        </details>
      </CardBody>
    </Card>
  );
}
