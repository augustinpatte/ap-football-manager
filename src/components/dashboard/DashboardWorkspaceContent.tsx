import { useEffect, useRef, useState } from "react";
import type { GameStateData, PlayerSelectionOptions } from "../../store/gameStore";
import { useRetiredPlayer } from "../playerProfile/useRetiredPlayer";
import PlayerProfile from "../playerProfile/PlayerProfile";
import TeamProfile from "../teamProfile";
import DashboardAlerts from "./DashboardAlerts";
import type { DashboardAlert } from "./dashboardHelpers";
import type { DashboardProfileNavigationState } from "./dashboardProfileNavigation";
import DashboardTabContent from "./DashboardTabContent";
import type { DashboardTabContentModel } from "./dashboardTabContentModel";
import { ShieldX } from "lucide-react";
import { useWorkspaceScroll } from "./useWorkspaceScroll";
import { useTranslation } from "react-i18next";

interface DashboardWorkspaceContentProps {
  dashboardAlerts: DashboardAlert[];
  gameState: GameStateData;
  profileNavigation: DashboardProfileNavigationState;
  dashboardTabContentModel: DashboardTabContentModel;
  /** The open screen's name, which labels the region that takes focus after an alert. */
  contentLabel?: string;
  onNavigate: (tab: string) => void;
  onSelectPlayer: (id: string, options?: PlayerSelectionOptions) => void;
  onSelectTeam: (id: string) => void;
  onGameUpdate: (state: GameStateData) => void;
  isUnemployed: boolean;
}

export default function DashboardWorkspaceContent({
  dashboardAlerts,
  gameState,
  profileNavigation,
  dashboardTabContentModel,
  contentLabel,
  onNavigate,
  onSelectPlayer,
  onSelectTeam,
  onGameUpdate,
  isUnemployed,
}: DashboardWorkspaceContentProps) {
  const { t } = useTranslation();
  const screenRegion = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const { onScroll } = useWorkspaceScroll(
    scroller,
    profileNavigation.activeTab,
    profileNavigation.selectedPlayerId !== null || profileNavigation.selectedTeamId !== null,
  );
  const [focusRequests, setFocusRequests] = useState(0);
  // An alert replaces the screen under the manager's focus; without this, focus stays on the alert
  // and a keyboard or screen-reader user has to tab back through everything to reach what opened.
  useEffect(() => {
    if (focusRequests > 0) screenRegion.current?.focus();
  }, [focusRequests]);
  const focusScreen = () => setFocusRequests((count) => count + 1);
  const openFromAlert = (tab: string) => {
    onNavigate(tab);
    focusScreen();
  };
  // A screen's own link replaces the screen too, and takes the focused button with it.
  const screenViewModel: DashboardTabContentModel = {
    ...dashboardTabContentModel,
    handlers: {
      ...dashboardTabContentModel.handlers,
      onNavigate: (...destination) => {
        dashboardTabContentModel.handlers.onNavigate(...destination);
        focusScreen();
      },
    },
  };
  const rosterPlayer = profileNavigation.selectedPlayerId
    ? (gameState.players.find((player) => player.id === profileNavigation.selectedPlayerId) ?? null)
    : null;
  const retiredPlayer = useRetiredPlayer(
    rosterPlayer === null ? profileNavigation.selectedPlayerId : null,
  );
  const selectedPlayer = rosterPlayer ?? retiredPlayer;
  const selectedTeam = profileNavigation.selectedTeamId
    ? (gameState.teams.find((team) => team.id === profileNavigation.selectedTeamId) ?? null)
    : null;

  return (
    // The workspace owns the page's scroll (layout rule L1); min-h-0 lets it shrink inside the column
    // so it scrolls rather than growing past the window.
    // `relative`: text kept for screen readers is positioned, and must scroll with this panel
    // instead of stretching the window behind it.
    <div
      ref={scroller}
      onScroll={onScroll}
      className="relative min-h-0 flex-1 overflow-auto bg-page p-6"
    >
      {isUnemployed && (
        <div className="mb-4 flex items-center gap-3 rounded-lg border border-line bg-warning-tint px-4 py-3">
          <ShieldX className="h-5 w-5 shrink-0 text-warning" />
          <p className="text-body text-warning">{t("dashboard.unemployedBanner")}</p>
        </div>
      )}

      {!selectedPlayer && !selectedTeam ? (
        <DashboardAlerts alerts={dashboardAlerts} onNavigate={openFromAlert} />
      ) : null}

      {selectedPlayer && !selectedTeam ? (
        <PlayerProfile
          player={selectedPlayer}
          gameState={gameState}
          isOwnClub={selectedPlayer.team_id === gameState.manager.team_id}
          startWithRenewalModal={profileNavigation.selectedPlayerOptions?.openRenewal === true}
          startWithTerminationModal={
            profileNavigation.selectedPlayerOptions?.openTermination === true
          }
          onSelectTeam={onSelectTeam}
          onGameUpdate={onGameUpdate}
        />
      ) : null}

      {selectedTeam ? (
        <TeamProfile
          team={selectedTeam}
          gameState={gameState}
          isOwnTeam={selectedTeam.id === gameState.manager.team_id}
          onSelectPlayer={onSelectPlayer}
        />
      ) : null}

      {!selectedPlayer && !selectedTeam ? (
        <section
          ref={screenRegion}
          aria-label={contentLabel}
          tabIndex={-1}
          className="rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page"
        >
          <DashboardTabContent viewModel={screenViewModel} />
        </section>
      ) : null}
    </div>
  );
}
