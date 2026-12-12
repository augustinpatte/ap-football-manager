import { useState } from "react";
import { useTranslation } from "react-i18next";

import type {
  AnalysisQuery,
  Benchmark,
  CompetitionScope,
  TeamAnalysis,
  Venue,
} from "../../services/teamAnalysisService";
import type { GameStateData } from "../../store/gameStore";
import ExportButtons from "../export/ExportButtons";
import { Card, CardBody } from "../ui";
import { type AnalysisNames, Filter, StatusNotes } from "./shared";
import {
  type AnalysisContext,
  DetailCard,
  MatchesCard,
  ResultsCard,
  SplitCard,
  StandingCard,
  TrendCard,
} from "./TeamAnalysisSections";
import { RankingsCard, ScatterCard } from "./TeamComparisonCards";
import { teamExport } from "./teamExport";
import { useTeamAnalysis } from "./useTeamAnalysis";

type Window = "all" | "5" | "10";

const SCOPES: CompetitionScope[] = ["competitive", "league", "cup", "continental"];
const VENUES: Venue[] = ["any", "home", "away"];
const WINDOWS: Window[] = ["all", "5", "10"];
const BENCHMARKS: Benchmark[] = ["competition", "worldwide"];

interface Choices {
  scope: CompetitionScope;
  competitionId: string;
  benchmark: Benchmark;
  venue: Venue;
  window: Window;
  season?: number;
}

const START: Choices = {
  scope: "league",
  competitionId: "",
  benchmark: "competition",
  venue: "any",
  window: "all",
};

function Filters({
  choices,
  change,
  analysis,
  names,
}: {
  choices: Choices;
  change: (patch: Partial<Choices>) => void;
  analysis: TeamAnalysis | null;
  names: AnalysisNames;
}) {
  const { t } = useTranslation();
  const competitions = analysis?.competitions ?? [];
  const options = <T extends string>(values: T[], prefix: string) =>
    values.map((value) => (
      <option key={value} value={value}>
        {t(`${prefix}.${value}`)}
      </option>
    ));
  return (
    <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
      <Filter
        label={t("analysis.competition.label")}
        value={choices.scope}
        onChange={(value) => change({ scope: value as CompetitionScope, competitionId: "" })}
      >
        {options(SCOPES, "analysis.competition")}
      </Filter>
      {competitions.length > 1 && (
        <Filter
          label={t("analysis.competition.one")}
          value={choices.competitionId}
          onChange={(competitionId) => change({ competitionId })}
        >
          <option value="">{t("analysis.competition.allOfKind")}</option>
          {competitions.map((c) => (
            <option key={c.competitionId} value={c.competitionId}>
              {names.competition(c.competitionId)}
            </option>
          ))}
        </Filter>
      )}
      <Filter
        label={t("analysis.benchmark.label")}
        value={choices.benchmark}
        onChange={(value) => change({ benchmark: value as Benchmark })}
      >
        {options(BENCHMARKS, "analysis.benchmark")}
      </Filter>
      <Filter
        label={t("analysis.venue.label")}
        value={choices.venue}
        onChange={(value) => change({ venue: value as Venue })}
      >
        {options(VENUES, "analysis.venue")}
      </Filter>
      <Filter
        label={t("analysis.window.label")}
        value={choices.window}
        onChange={(value) => change({ window: value as Window })}
      >
        {options(WINDOWS, "analysis.window")}
      </Filter>
      {analysis && analysis.seasonsAvailable.length > 1 && (
        <Filter
          label={t("analysis.season.label")}
          value={String(choices.season ?? analysis.season)}
          onChange={(value) => change({ season: Number(value), competitionId: "" })}
        >
          {analysis.seasonsAvailable.map((value) => (
            <option key={value} value={String(value)}>
              {String(value)}
            </option>
          ))}
        </Filter>
      )}
    </div>
  );
}

function Cards({ ctx }: { ctx: AnalysisContext }) {
  const { t, names, analysis, onSelectTeam } = ctx;
  const { standing } = analysis;
  if (analysis.summary.played === 0) {
    return (
      <Card>
        <CardBody>
          <p className="text-body text-fg-muted">{t("analysis.nothingSelected")}</p>
        </CardBody>
      </Card>
    );
  }
  return (
    <>
      <div className="grid gap-4 @split:grid-cols-2">
        <ResultsCard ctx={ctx} summary={analysis.summary} />
        <DetailCard ctx={ctx} summary={analysis.summary} />
        <SplitCard ctx={ctx} />
        <StandingCard ctx={ctx} />
      </div>
      <TrendCard ctx={ctx} />
      {standing && standing.clubs.length > 1 && (
        <>
          <RankingsCard
            standing={standing}
            teamId={analysis.teamId}
            names={names}
            t={t}
            onSelectTeam={onSelectTeam}
          />
          <ScatterCard standing={standing} teamId={analysis.teamId} names={names} t={t} />
        </>
      )}
      <MatchesCard ctx={ctx} />
    </>
  );
}

/** How one club is doing, against its competition, from the matches the game recorded. */
export default function TeamSection({
  gameState,
  teamId,
  names,
  onSelectTeam,
  onOpenMatch,
}: {
  gameState: GameStateData;
  teamId: string;
  names: AnalysisNames;
  onSelectTeam?: (clubId: string) => void;
  onOpenMatch: (fixtureId: string) => void;
}) {
  const { t } = useTranslation();
  const [choices, setChoices] = useState<Choices>(START);
  const change = (patch: Partial<Choices>) => setChoices((held) => ({ ...held, ...patch }));
  const query: AnalysisQuery = {
    teamId,
    season: choices.season,
    competition: choices.scope,
    competitionId: choices.competitionId || undefined,
    benchmark: choices.benchmark,
    venue: choices.venue,
    last: choices.window === "all" ? undefined : Number(choices.window),
  };
  const { analysis, status } = useTeamAnalysis(query, gameState.clock.current_date);
  const ctx: AnalysisContext | null = analysis
    ? { analysis, t, names, onSelectTeam, onOpenMatch }
    : null;

  return (
    <div className="@container flex flex-col gap-4">
      <Filters choices={choices} change={change} analysis={analysis} names={names} />
      {/* While the held figures are replaced, `aria-busy` says so; a line would shift them. */}
      {(!ctx || status === "failed") && <StatusNotes status={status} />}
      {status === "ready" && !ctx && (
        <Card>
          <CardBody>
            <p className="text-body text-fg-muted">{t("analysis.empty")}</p>
          </CardBody>
        </Card>
      )}
      {ctx && (
        <>
          <ExportButtons
            disabled={status === "loading"}
            build={() => teamExport(ctx.analysis, query, names, gameState.clock.current_date, t)}
          />
          <div className="flex flex-col gap-4" aria-busy={status === "loading"}>
            <Cards ctx={ctx} />
          </div>
        </>
      )}
    </div>
  );
}
