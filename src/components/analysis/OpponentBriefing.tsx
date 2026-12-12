import { useId } from "react";
import { useTranslation } from "react-i18next";

import { useKeyedQuery } from "../../hooks/useKeyedQuery";
import type { ExportDocument } from "../../lib/exports/exportTable";
import { getOpponentReport, type OpponentReport } from "../../services/analysisService";
import ExportButtons from "../export/ExportButtons";
import { Badge, Button, Card, CardBody, CardHeader } from "../ui";
import { figure, rankValue } from "./analysis.helpers";
import { insightText } from "./insightText";
import {
  type AnalysisNames,
  DataTable,
  HeadRow,
  LinkName,
  ROW_HEAD,
  StatusNotes,
  TD,
} from "./shared";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

interface BriefingProps {
  /** The club reported on; without one, the manager's next opponent. */
  teamId?: string;
  date: string;
  names: AnalysisNames;
  onSelectTeam?: (clubId: string) => void;
  onSelectPlayer?: (playerId: string) => void;
  onOpenMatch?: (fixtureId: string) => void;
  /** Offered when too little is recorded to advise: scouting is how to learn more. */
  onOpenScouting?: () => void;
}

interface ReportProps extends BriefingProps {
  report: OpponentReport;
}

function header(report: OpponentReport, names: AnalysisNames, t: TranslateFn): string[] {
  const lines: string[] = [];
  const fixture = report.fixture;
  if (fixture) {
    lines.push(
      t("analysis.opponent.fixture", {
        date: names.date(fixture.date),
        home: names.club(fixture.homeTeamId),
        away: names.club(fixture.awayTeamId),
        competition: names.competition(fixture.competitionId),
      }),
    );
  }
  if (report.league) {
    lines.push(
      t("analysis.opponent.league", {
        competition: names.competition(report.league.competitionId),
        position: report.league.position,
        points: report.league.points,
        played: report.league.played,
      }),
    );
  }
  if (fixture?.neutral) lines.push(t("analysis.opponent.neutral"));
  lines.push(
    t("analysis.opponent.setup", {
      formation: report.formation,
      style: t(`common.playStyles.${report.playStyle}`),
    }),
  );
  return lines;
}

const record = (s: OpponentReport["season"]) =>
  `${s.wins}-${s.draws}-${s.losses}, ${s.goalsFor}–${s.goalsAgainst}`;

function briefingExport(
  report: OpponentReport,
  names: AnalysisNames,
  t: TranslateFn,
): ExportDocument {
  return {
    title: `${t("analysis.opponent.title")} – ${names.club(report.teamId)}`,
    notes: [
      t("analysis.opponent.asOf", { date: names.date(report.asOf) }),
      ...header(report, names, t),
      t("analysis.opponent.publicOnly"),
      t("export.missing"),
    ],
    sections: [
      {
        title: t("analysis.opponent.form"),
        columns: ["date", "opponent", "venue", "result"].map((c) => t(`analysis.matches.${c}`)),
        rows: report.form.map((m) => [
          m.date,
          names.club(m.opponentId),
          t(m.home ? "analysis.venue.home" : "analysis.venue.away"),
          `${m.goalsFor}–${m.goalsAgainst}`,
        ]),
      },
      {
        title: t("analysis.standing.title"),
        columns: [
          t("analysis.standing.figure"),
          t("analysis.standing.value"),
          t("analysis.standing.rank"),
          t("analysis.export.compared"),
        ],
        rows: report.ranks.map((r) => [
          t(`analysis.standing.metric.${r.metric}`),
          r.value,
          r.rank,
          r.of,
        ]),
      },
      {
        title: t("analysis.opponent.dangers"),
        columns: ["name", "appearances", "goals", "assists", "rating"].map((c) =>
          t(`analysis.players.column.${c}`),
        ),
        rows: report.dangers.map(({ player }) => [
          player.name,
          player.appearances,
          player.goals,
          player.assists,
          player.averageRating,
        ]),
      },
      {
        title: t("analysis.kindOf.suggestion"),
        columns: [t("analysis.match.statement")],
        rows: report.suggestions.map((s) => [insightText(s, "analysis.opponent.insight", t)]),
      },
    ],
  };
}

function Form({ report, names, onOpenMatch }: ReportProps) {
  const { t } = useTranslation();
  return (
    <Card>
      <CardHeader>{t("analysis.opponent.form")}</CardHeader>
      <CardBody>
        {report.form.length === 0 ? (
          <p className="text-caption text-fg-muted">{t("analysis.empty")}</p>
        ) : (
          <ul className="space-y-1 text-body text-fg">
            {report.form.map((m) => (
              <li key={m.fixtureId} className="flex flex-wrap items-center gap-2">
                <Badge>{t(`analysis.outcome.${m.outcome}`)}</Badge>
                <LinkName onClick={onOpenMatch ? () => onOpenMatch(m.fixtureId) : undefined}>
                  {`${m.goalsFor}–${m.goalsAgainst} ${names.club(m.opponentId)}`}
                </LinkName>
                <span className="text-caption text-fg-muted">
                  {names.date(m.date)} · {t(m.home ? "analysis.venue.home" : "analysis.venue.away")}
                </span>
              </li>
            ))}
          </ul>
        )}
        <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-body">
          {(
            [
              ["analysis.opponent.season", report.season],
              ["analysis.venue.home", report.home],
              ["analysis.venue.away", report.away],
            ] as const
          ).map(([key, summary]) => (
            <div key={key} className="contents">
              <dt className="text-fg-muted">{t(key)}</dt>
              <dd className="tabular-nums text-fg">{record(summary)}</dd>
            </div>
          ))}
        </dl>
        {report.timelines > 0 && (
          <p className="mt-2 text-caption text-fg-muted">
            {t("analysis.opponent.late", {
              scored: report.lateGoalsFor,
              conceded: report.lateGoalsAgainst,
              matches: report.timelines,
            })}
          </p>
        )}
      </CardBody>
    </Card>
  );
}

function Strengths({ report }: ReportProps) {
  const { t } = useTranslation();
  return (
    <Card>
      <CardHeader>{t("analysis.opponent.strengths")}</CardHeader>
      <CardBody>
        {report.ranks.length === 0 ? (
          <p className="text-caption text-fg-muted">{t("analysis.opponent.noRanks")}</p>
        ) : (
          <DataTable caption={t("analysis.opponent.strengths")}>
            <HeadRow labels={["figure", "value", "rank"].map((c) => t(`analysis.standing.${c}`))} />
            <tbody className="divide-y divide-line">
              {report.ranks.map((rank) => (
                <tr key={rank.metric}>
                  <th scope="row" className={ROW_HEAD}>
                    {t(`analysis.standing.metric.${rank.metric}`)}
                  </th>
                  <td className={TD}>{rankValue(rank)}</td>
                  <td className={TD}>
                    {t("analysis.standing.of", { rank: rank.rank, of: rank.of })}{" "}
                    {report.strengths.includes(rank.metric) && (
                      <Badge>{t("analysis.opponent.strength")}</Badge>
                    )}
                    {report.weaknesses.includes(rank.metric) && (
                      <Badge>{t("analysis.opponent.weakness")}</Badge>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </DataTable>
        )}
      </CardBody>
    </Card>
  );
}

function Dangers({ report, onSelectPlayer }: ReportProps) {
  const { t } = useTranslation();
  return (
    <Card>
      <CardHeader>{t("analysis.opponent.dangers")}</CardHeader>
      <CardBody>
        {report.dangers.length === 0 ? (
          <p className="text-caption text-fg-muted">{t("analysis.opponent.noDangers")}</p>
        ) : (
          <ul className="space-y-1 text-body text-fg">
            {report.dangers.map(({ player, injured }) => (
              <li key={player.playerId}>
                <LinkName
                  onClick={onSelectPlayer ? () => onSelectPlayer(player.playerId) : undefined}
                >
                  {player.name}
                </LinkName>{" "}
                <span className="text-fg-muted">
                  {t("analysis.players.topLine", {
                    goals: player.goals,
                    assists: player.assists,
                    appearances: player.appearances,
                  })}
                  {player.averageRating === null ? "" : ` · ${figure(player.averageRating)}`}
                </span>{" "}
                {injured && <Badge>{t("analysis.compare.injured")}</Badge>}
              </li>
            ))}
          </ul>
        )}
      </CardBody>
    </Card>
  );
}

function Suggestions({ report, onOpenScouting }: ReportProps) {
  const { t } = useTranslation();
  const headingId = useId();
  return (
    <Card>
      <CardHeader>
        <span id={headingId}>{t("analysis.opponent.suggestions")}</span>
      </CardHeader>
      <CardBody>
        <ul aria-labelledby={headingId} className="list-disc space-y-1 pl-5 text-body text-fg">
          {report.suggestions.map((s) => (
            <li key={s.key}>{insightText(s, "analysis.opponent.insight", t)}</li>
          ))}
        </ul>
        <p className="mt-2 text-caption text-fg-muted">{t("analysis.opponent.optional")}</p>
        {onOpenScouting && report.suggestions.some((s) => s.key === "littleRecorded") && (
          <div className="mt-2">
            <Button size="sm" variant="outline" onClick={onOpenScouting}>
              {t("analysis.opponent.openScouting")}
            </Button>
          </div>
        )}
      </CardBody>
    </Card>
  );
}

/** What is known of an opponent before the match, from public records only. */
export default function OpponentBriefing(props: BriefingProps) {
  const { t } = useTranslation();
  const { teamId, date, names, onSelectTeam } = props;
  const { data, status } = useKeyedQuery(`opponent|${teamId ?? ""}`, date, () =>
    getOpponentReport(teamId),
  );
  if (!data) {
    return (
      <>
        <StatusNotes status={status} />
        {status === "ready" && (
          <p className="text-body text-fg-muted">{t("analysis.opponent.none")}</p>
        )}
      </>
    );
  }
  const reportProps = { ...props, report: data };
  return (
    <div className="@container flex flex-col gap-4">
      <div>
        <h2 className="font-heading text-heading font-bold text-fg">
          <LinkName onClick={onSelectTeam ? () => onSelectTeam(data.teamId) : undefined}>
            {names.club(data.teamId)}
          </LinkName>
        </h2>
        {header(data, names, t).map((line) => (
          <p key={line} className="text-body text-fg-muted">
            {line}
          </p>
        ))}
        <p className="text-caption text-fg-muted">
          {t("analysis.opponent.asOf", { date: names.date(data.asOf) })}{" "}
          {t("analysis.opponent.publicOnly")}
        </p>
      </div>
      <ExportButtons build={() => briefingExport(data, names, t)} />
      <Suggestions {...reportProps} />
      <div className="grid gap-4 @split:grid-cols-2">
        <Form {...reportProps} />
        <Strengths {...reportProps} />
      </div>
      <Dangers {...reportProps} />
    </div>
  );
}
