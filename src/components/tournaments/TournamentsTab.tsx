import { orderStandings } from "../../lib/standings";
import { useState } from "react";
import { useRefreshFailure } from "../../hooks/useRefreshFailure";
import CompetitionsOverview from "./CompetitionsOverview";
import TournamentsAwardsGrid from "./TournamentsAwardsGrid";
import {
  buildTopScorers,
  isKnockoutCompetition,
  summarizeCompetitionProgress,
} from "./TournamentsTab.helpers";
import { useSeasonAwards } from "./useSeasonAwards";
import { useTournamentsData } from "./useTournamentsData";
import type { GameStateData } from "../../store/gameStore";
import LeaguePhaseOverview from "./LeaguePhaseOverview";
import LeaguePhaseView from "./LeaguePhaseView";
import { leaguePhaseOf } from "../../lib/leaguePhase";
import TournamentsFixturesView from "./TournamentsFixturesView";
import TournamentsHistoryView from "./TournamentsHistoryView";
import TournamentsLeagueHeader from "./TournamentsLeagueHeader";
import TournamentsOverview from "./TournamentsOverview";
import TournamentsStandingsView from "./TournamentsStandingsView";
import TournamentsViewTabs, { type TournamentsView } from "./TournamentsViewTabs";
import type { TournamentsTeamLookup } from "./teamLookup";
import { nationalTeamDisplayName } from "../../lib/nationalTeams";
import { Card, CardBody, Badge, RefreshFailedNotice } from "../ui";
import { Trophy } from "lucide-react";
import {
  getCompetitiveFixtures,
  getPromotionRelegationZones,
  formatMatchDate,
} from "../../lib/helpers";
import { useTranslation } from "react-i18next";
import { isSeasonComplete } from "../../lib/seasonContext";

interface TournamentsTabProps {
  gameState: GameStateData;
  onSelectTeam: (id: string) => void;
  onSelectPlayer?: (id: string) => void;
}

export default function TournamentsTab({
  gameState,
  onSelectTeam,
  onSelectPlayer,
}: TournamentsTabProps) {
  const { t } = useTranslation();
  const refresh = useRefreshFailure();
  const {
    teamNames,
    nationalTeamNames,
    nationalTeamNameKeys,
    playerNames,
    userTeamId,
    seasonContext,
    isPreseason,
    activeCompetitions,
    setSelectedCompetitionId,
    league,
    currentSeason,
    worldCupChampion,
    history,
  } = useTournamentsData(gameState, refresh);

  const [view, setView] = useState<TournamentsView>("overview");
  const { awards, awardsLoadState, retryAwards } = useSeasonAwards(
    currentSeason,
    view === "awards",
    gameState.clock?.current_date,
  );

  if (!league) {
    return (
      <div className="max-w-4xl mx-auto text-center py-12">
        <Trophy className="w-12 h-12 text-gray-300 dark:text-navy-600 mx-auto mb-3" />
        <p className="text-gray-500 dark:text-gray-400 text-sm">{t("tournaments.noActive")}</p>
      </div>
    );
  }

  const standings = orderStandings(league);

  const leaguePhase = leaguePhaseOf(league);
  // A league phase is neither a bracket nor a plain table: it has screens of its own.
  const isKnockout = isKnockoutCompetition(league) && !leaguePhase;
  const knockoutRounds = league.knockout_rounds ?? [];
  const groups = league.groups ?? [];
  const zones = isKnockout
    ? { promotionSlots: 0, relegationSlots: 0 }
    : getPromotionRelegationZones(activeCompetitions, league);
  const participantCount = league.participant_ids?.length ?? league.standings.length;

  const competitiveFixtures = getCompetitiveFixtures(league.fixtures);

  const progress = summarizeCompetitionProgress(competitiveFixtures);
  const { sortedMatchdays } = progress;
  // The backend decides when the season is over; counting played matchdays here asked only the
  // selected competition, which need not be the user's.
  const seasonComplete = isSeasonComplete(gameState);

  // Build fallback player name lookup from gameState.players while slice loads.
  const fallbackPlayerNames = Object.fromEntries(
    (gameState.players ?? []).map((p) => [
      p.id,
      {
        match_name: p.match_name,
        full_name: p.full_name,
        team_id: p.team_id ?? null,
        team_name: teamNames[p.team_id ?? ""] ?? null,
      },
    ]),
  );
  const resolvedPlayerNames =
    Object.keys(playerNames).length > 0 ? playerNames : fallbackPlayerNames;

  const topScorers = buildTopScorers(competitiveFixtures, resolvedPlayerNames);

  const isClubTeam = (id: string) => id in teamNames;
  const resolveTeamName = (id: string) => {
    if (id in teamNames) return teamNames[id];
    return nationalTeamDisplayName(nationalTeamNameKeys[id], nationalTeamNames[id] ?? id, t);
  };

  const teams: TournamentsTeamLookup = {
    userTeamId,
    isClubTeam,
    resolveTeamName,
    onSelectTeam,
  };

  return (
    <div>
      {refresh.failed ? (
        <RefreshFailedNotice
          className="mb-5"
          onRetry={refresh.retry}
          reference={refresh.reference}
        />
      ) : null}
      {isPreseason && (
        <Card accent="accent" className="mb-5">
          <CardBody>
            <div className="flex flex-col gap-1.5">
              <div className="flex flex-wrap items-center gap-2">
                <Badge variant="accent" size="sm">
                  {t(`season.phases.${seasonContext.phase}`)}
                </Badge>
                <span className="text-sm font-heading font-bold text-gray-800 dark:text-gray-100">
                  {seasonContext.season_start
                    ? t("season.startsOn", {
                        date: formatMatchDate(seasonContext.season_start),
                      })
                    : t("season.noOpener")}
                </span>
              </div>
              <p className="text-xs text-gray-500 dark:text-gray-400">
                {t("season.tournamentsPreseasonHint")}
              </p>
            </div>
          </CardBody>
        </Card>
      )}

      <TournamentsLeagueHeader
        league={league}
        activeCompetitions={activeCompetitions}
        onSelectCompetition={setSelectedCompetitionId}
        participantCount={participantCount}
        progress={progress}
        worldCupChampion={worldCupChampion}
      />

      <TournamentsViewTabs view={view} onSelectView={setView} isKnockout={isKnockout} />

      {view === "overview" && leaguePhase && (
        <LeaguePhaseOverview
          competition={league}
          state={leaguePhase}
          topScorers={topScorers}
          teams={teams}
          onSelectPlayer={onSelectPlayer}
        />
      )}

      {view === "overview" && !leaguePhase && (
        <TournamentsOverview
          standings={standings}
          groups={groups}
          knockoutRounds={knockoutRounds}
          isKnockout={isKnockout}
          isPreseason={isPreseason}
          topScorers={topScorers}
          teams={teams}
          onSelectPlayer={onSelectPlayer}
        />
      )}

      {view === "overview" && activeCompetitions.length > 1 && (
        <div className="mt-5">
          <CompetitionsOverview
            competitions={activeCompetitions}
            userTeamId={userTeamId}
            onSelect={setSelectedCompetitionId}
          />
        </div>
      )}

      {view === "standings" && leaguePhase && (
        <LeaguePhaseView competition={league} state={leaguePhase} teams={teams} />
      )}

      {view === "standings" && !leaguePhase && (
        <TournamentsStandingsView
          league={league}
          standings={standings}
          groups={groups}
          knockoutRounds={knockoutRounds}
          isKnockout={isKnockout}
          isPreseason={isPreseason}
          zones={zones}
          teams={teams}
        />
      )}

      {/* Fixtures */}
      {view === "fixtures" && (
        <TournamentsFixturesView sortedMatchdays={sortedMatchdays} teams={teams} />
      )}
      {view === "history" && (
        <TournamentsHistoryView competition={league} history={history} teams={teams} />
      )}
      {/* Awards */}
      {view === "awards" && (
        <TournamentsAwardsGrid
          awards={awards}
          awardsLoadState={awardsLoadState}
          retryAwards={retryAwards}
          seasonComplete={seasonComplete}
          onSelectTeam={onSelectTeam}
          onSelectPlayer={onSelectPlayer}
        />
      )}
    </div>
  );
}
