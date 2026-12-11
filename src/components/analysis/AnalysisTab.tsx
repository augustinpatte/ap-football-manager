import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { formatDate } from "../../lib/dateFormatting";
import type { CompetitionScope, Venue } from "../../services/teamAnalysisService";
import type { GameStateData } from "../../store/gameStore";
import { Card, CardBody, Select } from "../ui";
import {
  type AnalysisContext,
  DetailCard,
  MatchesCard,
  ResultsCard,
  SplitCard,
  StandingCard,
  TrendCard,
} from "./TeamAnalysisSections";
import { useTeamAnalysis } from "./useTeamAnalysis";

type Window = "all" | "5" | "10";

const SCOPES: CompetitionScope[] = ["competitive", "league", "cup", "continental"];
const VENUES: Venue[] = ["any", "home", "away"];
const WINDOWS: Window[] = ["all", "5", "10"];

interface AnalysisTabProps {
  gameState: GameStateData;
  onSelectTeam?: (clubId: string) => void;
}

function Filter({
  label,
  value,
  onChange,
  children,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  children: React.ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex items-center gap-2">
      <label htmlFor={id} className="text-body text-fg-muted">
        {label}
      </label>
      <Select id={id} selectSize="sm" value={value} onChange={(e) => onChange(e.target.value)}>
        {children}
      </Select>
    </div>
  );
}

/** The manager's club: how it is doing, measured only where the game measured it, and said so. */
export default function AnalysisTab({ gameState, onSelectTeam }: AnalysisTabProps) {
  const { t, i18n } = useTranslation();
  const [scope, setScope] = useState<CompetitionScope>("league");
  const [venue, setVenue] = useState<Venue>("any");
  const [window, setWindow] = useState<Window>("all");
  const [season, setSeason] = useState<number | undefined>(undefined);
  const teamId = gameState.manager.team_id ?? "";
  const { analysis, status } = useTeamAnalysis(
    {
      teamId,
      season,
      competition: scope,
      venue,
      last: window === "all" ? undefined : Number(window),
    },
    gameState.clock.current_date,
  );

  const ctx: AnalysisContext | null = analysis
    ? {
        analysis,
        t,
        clubName: (id) => gameState.teams.find((team) => team.id === id)?.name ?? id,
        formatDate: (date) => formatDate(date, i18n.language),
        onSelectTeam,
      }
    : null;

  return (
    <div className="mx-auto flex max-w-page flex-col gap-4 p-4">
      <div>
        <h1 className="text-title font-heading font-bold text-fg">{t("analysis.title")}</h1>
        <p className="text-body text-fg-muted">{t("analysis.subtitle")}</p>
      </div>
      <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
        <Filter
          label={t("analysis.competition.label")}
          value={scope}
          onChange={(value) => setScope(value as CompetitionScope)}
        >
          {SCOPES.map((value) => (
            <option key={value} value={value}>
              {t(`analysis.competition.${value}`)}
            </option>
          ))}
        </Filter>
        <Filter
          label={t("analysis.venue.label")}
          value={venue}
          onChange={(value) => setVenue(value as Venue)}
        >
          {VENUES.map((value) => (
            <option key={value} value={value}>
              {t(`analysis.venue.${value}`)}
            </option>
          ))}
        </Filter>
        <Filter
          label={t("analysis.window.label")}
          value={window}
          onChange={(value) => setWindow(value as Window)}
        >
          {WINDOWS.map((value) => (
            <option key={value} value={value}>
              {t(`analysis.window.${value}`)}
            </option>
          ))}
        </Filter>
        {analysis && analysis.seasonsAvailable.length > 1 && (
          <Filter
            label={t("analysis.season.label")}
            value={String(analysis.season)}
            onChange={(value) => setSeason(Number(value))}
          >
            {analysis.seasonsAvailable.map((value) => (
              <option key={value} value={String(value)}>
                {String(value)}
              </option>
            ))}
          </Filter>
        )}
      </div>
      {status === "loading" && (
        <p role="status" className="text-caption text-fg-muted">
          {t("analysis.loading")}
        </p>
      )}
      {status === "failed" && (
        <p role="alert" className="text-caption text-danger">
          {t("analysis.failed")}
        </p>
      )}
      {status === "ready" && !ctx && (
        <Card>
          <CardBody>
            <p className="text-body text-fg-muted">{t("analysis.empty")}</p>
          </CardBody>
        </Card>
      )}
      {ctx && (
        <>
          {ctx.analysis.summary.played === 0 ? (
            <Card>
              <CardBody>
                <p className="text-body text-fg-muted">{t("analysis.nothingSelected")}</p>
              </CardBody>
            </Card>
          ) : (
            <div className="grid gap-4 @split:grid-cols-2">
              <ResultsCard ctx={ctx} summary={ctx.analysis.summary} />
              <DetailCard ctx={ctx} summary={ctx.analysis.summary} />
              <SplitCard ctx={ctx} />
              <StandingCard ctx={ctx} />
            </div>
          )}
          <TrendCard ctx={ctx} />
          <MatchesCard ctx={ctx} />
        </>
      )}
    </div>
  );
}
