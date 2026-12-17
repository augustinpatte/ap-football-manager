import { useId } from "react";
import { useTranslation } from "react-i18next";

import type { ExportDocument } from "../../lib/exports/exportTable";
import type {
  Insight,
  InsightKind,
  MatchReview,
  Moment,
  SideFigures,
} from "../../services/analysisService";
import ExportButtons from "../export/ExportButtons";
import { insightText } from "./insightText";
import { type AnalysisNames, DataTable, HeadRow, LinkName, ROW_HEAD, TD } from "./shared";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

const KINDS: InsightKind[] = ["observation", "interpretation", "suggestion"];

const FIGURES: Array<[string, (side: SideFigures) => number | null]> = [
  ["shots", (s) => s.shots],
  ["shotsOnTarget", (s) => s.shotsOnTarget],
  ["possession", (s) => s.possession],
  ["passesCompleted", (s) => s.passesCompleted],
  ["passesAttempted", (s) => s.passesAttempted],
  ["tackles", (s) => s.tacklesWon],
  ["interceptions", (s) => s.interceptions],
  ["fouls", (s) => s.fouls],
  ["corners", (s) => s.corners],
  ["yellowCards", (s) => s.yellowCards],
  ["redCards", (s) => s.redCards],
];

function score(review: MatchReview): string {
  const { home, away } = review;
  const goals = `${home.teamName} ${home.goals}–${away.goals} ${away.teamName}`;
  return home.penalties === null || away.penalties === null
    ? goals
    : `${goals} (${home.penalties}–${away.penalties})`;
}

function momentText(moment: Moment, t: TranslateFn): string {
  const player = moment.playerName || t("common.unknown");
  const own = moment.ownGoal ? ` ${t("analysis.match.ownGoal")}` : "";
  const other = moment.otherName
    ? ` ${t(moment.event === "Substitution" ? "analysis.match.replaced" : "analysis.match.assist", {
        player: moment.otherName,
      })}`
    : "";
  return `${t(`analysis.match.event.${moment.event}`)} · ${player}${own}${other}`;
}

/** The competition the match was part of; a friendly is part of none. */
function matchKind(review: MatchReview, names: AnalysisNames, t: TranslateFn): string {
  return review.competition === "Friendly"
    ? t("analysis.kind.Friendly")
    : names.competition(review.competitionId);
}

/** The analysis as an export: score, figures, timeline and the statements, each with its kind. */
function reviewExport(review: MatchReview, names: AnalysisNames, t: TranslateFn): ExportDocument {
  return {
    title: score(review),
    notes: [
      `${names.date(review.date)} · ${matchKind(review, names, t)}`,
      review.measured ? t("analysis.match.measured") : t("analysis.match.insight.notMeasured"),
      t("export.missing"),
    ],
    sections: [
      {
        title: t("analysis.match.figures"),
        columns: [t("analysis.standing.figure"), review.home.teamName, review.away.teamName],
        rows: FIGURES.map(([key, read]) => [
          t(`analysis.match.figure.${key}`),
          read(review.home),
          read(review.away),
        ]),
      },
      {
        title: t("analysis.match.timeline"),
        columns: [t("analysis.match.minute"), t("analysis.match.club"), t("analysis.match.what")],
        rows: review.moments.map((m) => [
          m.minute,
          m.home ? review.home.teamName : review.away.teamName,
          momentText(m, t),
        ]),
      },
      {
        title: t("analysis.match.analysis"),
        columns: [t("analysis.match.kind"), t("analysis.match.statement")],
        rows: review.insights.map((insight) => [
          t(`analysis.kindOf.${insight.kind}`),
          insightText(insight, "analysis.match.insight", t),
        ]),
      },
    ],
  };
}

function Statements({ insights, kind }: { insights: Insight[]; kind: InsightKind }) {
  const { t } = useTranslation();
  const headingId = useId();
  const of = insights.filter((insight) => insight.kind === kind);
  if (of.length === 0) return null;
  return (
    <section aria-labelledby={headingId}>
      <h4 id={headingId} className="font-heading text-body font-bold text-fg">
        {t(`analysis.kindOf.${kind}`)}
      </h4>
      <ul className="mt-1 list-disc space-y-1 pl-5 text-body text-fg">
        {of.map((insight) => (
          <li key={`${insight.key}-${JSON.stringify(insight.params)}`}>
            {insightText(insight, "analysis.match.insight", t)}
          </li>
        ))}
      </ul>
    </section>
  );
}

interface ViewProps {
  review: MatchReview;
  names: AnalysisNames;
  onSelectTeam?: (clubId: string) => void;
  onSelectPlayer?: (playerId: string) => void;
}

function Figures({ review, names, onSelectTeam }: ViewProps) {
  const { t } = useTranslation();
  const link = (side: SideFigures) => (
    <LinkName onClick={onSelectTeam ? () => onSelectTeam(side.teamId) : undefined}>
      {side.teamName || names.club(side.teamId)}
    </LinkName>
  );
  const value = (side: SideFigures, read: (s: SideFigures) => number | null) => {
    const found = read(side);
    return found === null ? t("analysis.notMeasured") : found;
  };
  return (
    <DataTable caption={t("analysis.match.figures")}>
      <thead>
        <tr className="border-b border-line text-fg-muted">
          <th scope="col" className={ROW_HEAD}>
            {t("analysis.standing.figure")}
          </th>
          <th scope="col" className={TD}>
            {link(review.home)}
          </th>
          <th scope="col" className={TD}>
            {link(review.away)}
          </th>
        </tr>
      </thead>
      <tbody className="divide-y divide-line">
        {FIGURES.map(([key, read]) => (
          <tr key={key}>
            <th scope="row" className={ROW_HEAD}>
              {t(`analysis.match.figure.${key}`)}
            </th>
            <td className={TD}>{value(review.home, read)}</td>
            <td className={TD}>{value(review.away, read)}</td>
          </tr>
        ))}
      </tbody>
    </DataTable>
  );
}

/** How the engine that played the match counted a pass, so the two engines' figures are not read as one. */
function PassDefinition({ review }: { review: MatchReview }) {
  const { t } = useTranslation();
  const definition = review.home.passDefinition ?? review.away.passDefinition ?? null;
  if (definition === null) return null;
  return (
    <p role="note" className="mt-2 text-caption text-fg-muted">
      {t(`analysis.match.passDefinition.${definition}`)}
    </p>
  );
}

function Timeline({ review, onSelectPlayer }: ViewProps) {
  const { t } = useTranslation();
  if (review.moments.length === 0) {
    return (
      <p role="note" className="text-caption text-fg-muted">
        {t("analysis.match.noTimeline")}
      </p>
    );
  }
  return (
    <>
      <DataTable caption={t("analysis.match.timeline")}>
        <HeadRow
          labels={[t("analysis.match.minute"), t("analysis.match.club"), t("analysis.match.what")]}
        />
        <tbody className="divide-y divide-line">
          {review.moments.map((moment) => {
            const id = moment.playerId;
            return (
              <tr key={`${moment.minute}-${moment.event}-${id}-${moment.otherPlayerId}`}>
                <th scope="row" className={ROW_HEAD}>
                  {t("analysis.match.atMinute", { minute: moment.minute })}
                </th>
                <td className={TD}>{moment.home ? review.home.teamName : review.away.teamName}</td>
                <td className={TD}>
                  <LinkName onClick={onSelectPlayer && id ? () => onSelectPlayer(id) : undefined}>
                    {momentText(moment, t)}
                  </LinkName>
                </td>
              </tr>
            );
          })}
        </tbody>
      </DataTable>
      {review.timeline === "goalsOnly" && (
        <p role="note" className="mt-1 text-caption text-fg-muted">
          {t("analysis.match.goalsOnly")}
        </p>
      )}
    </>
  );
}

/** A finished match, explained from what was recorded of it. */
export default function MatchReviewView(props: ViewProps) {
  const { t } = useTranslation();
  const { review, names } = props;
  return (
    <div className="flex flex-col gap-4">
      <div>
        <p className="font-heading text-heading font-bold text-fg">{score(review)}</p>
        <p className="text-caption text-fg-muted">
          {names.date(review.date)} · {matchKind(review, names, t)}
          {review.extraTime ? ` · ${t("analysis.match.extraTime")}` : ""}
        </p>
      </div>
      <ExportButtons build={() => reviewExport(review, names, t)} />
      {KINDS.map((kind) => (
        <Statements key={kind} insights={review.insights} kind={kind} />
      ))}
      <Figures {...props} />
      <PassDefinition review={props.review} />
      <Timeline {...props} />
    </div>
  );
}
