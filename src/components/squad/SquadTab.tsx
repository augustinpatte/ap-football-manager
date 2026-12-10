import SeniorRegistrationCard from "./registration/SeniorRegistrationCard";
import InteractionLauncher from "../interactions/InteractionLauncher";
import { useTranslation } from "react-i18next";
import { type GameStateData, useGameStore } from "../../store/gameStore";
import type { PlayerSelectionOptions } from "../../store/gameStore";
import { useFetchedSquad } from "../../hooks/useFetchedSquad";
import { useRefreshFailure } from "../../hooks/useRefreshFailure";
import { RefreshFailedNotice } from "../ui";
import SquadRosterView from "./SquadRosterView";
import type { SquadListFilters, SquadListSortState } from "./SquadRosterView.state";

interface SquadTabProps {
  gameState: GameStateData | null;
  managerId: string;
  onSelectPlayer: (id: string, options?: PlayerSelectionOptions) => void;
  onGameUpdate?: (g: GameStateData) => void;
  sortState?: SquadListSortState;
  onSortStateChange?: (sortState: SquadListSortState) => void;
  filters?: SquadListFilters;
  onFiltersChange?: (filters: SquadListFilters) => void;
}

export default function SquadTab({
  gameState,
  managerId,
  onSelectPlayer,
  onGameUpdate,
  sortState,
  onSortStateChange,
  filters,
  onFiltersChange,
}: SquadTabProps) {
  const { t } = useTranslation();
  const { sessionState } = useGameStore();

  const teamId = sessionState?.manager?.team_id ?? gameState?.manager?.team_id ?? null;
  const clockDate = sessionState?.clock.current_date ?? gameState?.clock.current_date ?? "";
  const refresh = useRefreshFailure();
  const [fetchedSquad, setFetchedSquad] = useFetchedSquad(
    teamId,
    clockDate,
    sessionState ?? gameState,
    refresh,
  );

  const team =
    sessionState?.team ?? gameState?.teams.find((t) => t.manager_id === managerId) ?? null;
  const players = fetchedSquad ?? gameState?.players.filter((p) => p.team_id === teamId) ?? [];

  const handleMutationComplete = (game: GameStateData) => {
    onGameUpdate?.(game);
    if (teamId) {
      setFetchedSquad(game.players.filter((p) => p.team_id === teamId));
    }
  };

  if (!team) {
    return <p className="text-gray-500 dark:text-gray-400">{t("common.unemployed")}</p>;
  }

  return (
    <>
      {refresh.failed ? (
        <RefreshFailedNotice
          className="mb-3"
          onRetry={refresh.retry}
          reference={refresh.reference}
        />
      ) : null}
      <div className="mb-4 flex flex-wrap items-start gap-3">
        <InteractionLauncher
          target={{ kind: "teamMeeting" }}
          onGameUpdate={handleMutationComplete}
        />
      </div>
      <SeniorRegistrationCard
        className="mb-4"
        gameState={gameState}
        onGameUpdate={handleMutationComplete}
        onSelectPlayer={onSelectPlayer}
      />
      <SquadRosterView
        players={players}
        team={team}
        clockDate={clockDate}
        onSelectPlayer={onSelectPlayer}
        onMutationComplete={handleMutationComplete}
        sortState={sortState}
        onSortStateChange={onSortStateChange}
        filters={filters}
        onFiltersChange={onFiltersChange}
        protectedPlayerIds={gameState?.delegation?.protected_players}
      />
    </>
  );
}
