import { useSquadFitness } from "../hooks/useSquadFitness";
import { lookUpActiveCareer } from "../services/careerSession";
import { useCareerHydration } from "../hooks/useCareerHydration";
import { CareerLoadState } from "../components/career/CareerLoadState";
import { useCallback, useEffect, useRef, useState } from "react";
import { applyExtraTranslations } from "../lib/extraTranslations";
import type { JSX } from "react";
import { useNavigate } from "react-router-dom";
import { getActiveSaveId, exitToMenu } from "../services/sessionService";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import type { MatchModeType } from "../hooks/useAdvanceTime";
import { useGameStore } from "../store/gameStore";
import type { GameStateData, PlayerSelectionOptions } from "../store/gameStore";
import DashboardHeader, {
  type DashboardMatchModeMeta,
} from "../components/dashboard/DashboardHeader";
import DashboardOverlays from "../components/dashboard/DashboardOverlays";
import FastForwardDialog from "../components/dashboard/FastForwardDialog";
import { reportNavigation } from "../components/dashboard/useReportNavigation";
import FiredModal from "../components/dashboard/FiredModal";
import DashboardSidebar from "../components/dashboard/DashboardSidebar";
import DashboardWorkspaceContent from "../components/dashboard/DashboardWorkspaceContent";
import {
  createDashboardProfileNavigationState,
  goBackDashboardProfile,
  hasDashboardProfileHistory,
  navigateDashboardProfiles,
  openDashboardSearchPlayer,
  openDashboardSearchTeam,
  openProfileTitle,
  selectDashboardPlayer,
  selectDashboardTeam,
  type DashboardNavigateContext,
} from "../components/dashboard/dashboardProfileNavigation";
import { createDashboardTabContentModel } from "../components/dashboard/dashboardTabContentModel";
import {
  DEFAULT_SQUAD_LIST_FILTERS,
  DEFAULT_SQUAD_LIST_SORT_STATE,
  type SquadListFilters,
  type SquadListSortState,
} from "../components/squad/SquadRosterView.state";
import {
  isOnboardingPageTab,
  loadVisitedOnboardingTabs,
  saveVisitedOnboardingTabs,
} from "../components/home/HomeTab.helpers";
import {
  getDashboardAlerts,
  getDashboardSearchResults,
  clubCompetitionLabel,
  getManagerTeamName,
  getTodayMatchFixture,
  getUnreadMessagesCount,
} from "../components/dashboard/dashboardHelpers";
import { useAdvanceTime } from "../hooks/useAdvanceTime";
import { useFastForward } from "../hooks/useFastForward";
import { Cpu, Eye, Gamepad2 } from "lucide-react";
import { formatDate, formatDateFull, getFixtureCompetitionName } from "../lib/helpers";
import { useTranslation } from "react-i18next";
import { useClubLeagueStanding } from "../components/teamProfile/useClubLeagueStanding";
import { useSettingsStore } from "../store/settingsStore";
import {
  getBackgroundPortraitPrewarmKey,
  queueBackgroundPortraitPrewarm,
} from "../services/portraitService";
import { getFinanceSnapshot, type TeamFinanceSnapshotData } from "../services/financeService";
import { isSeasonComplete } from "../lib/seasonContext";
import { failureText } from "../utils/failureText";

const CLUB_TABS = new Set([
  "Squad",
  "DressingRoom",
  "Tactics",
  "Training",
  "Staff",
  "Scouting",
  "Youth",
  "Finances",
  "Transfers",
  "Analysis",
]);

const TAB_TRANSLATION_KEYS: Record<string, string> = {
  Home: "dashboard.home",
  Inbox: "dashboard.inbox",
  Manager: "dashboard.manager",
  Squad: "dashboard.squad",
  DressingRoom: "dashboard.dressingRoom",
  Tactics: "dashboard.tactics",
  Training: "dashboard.training",
  Staff: "dashboard.staff",
  Finances: "dashboard.finances",
  Transfers: "dashboard.transfers",
  Analysis: "dashboard.analysis",
  TransferCentre: "transfers.centre",
  GlobalMarket: "globalMarket.title",
  Players: "dashboard.players",
  Managers: "dashboard.managers",
  HallOfFame: "dashboard.hallOfFame",
  Teams: "dashboard.teams",
  Tournaments: "dashboard.tournaments",
  Schedule: "dashboard.schedule",
  News: "dashboard.news",
  Scouting: "dashboard.scouting",
  Youth: "dashboard.youthAcademy",
};

interface DashboardProps {
  /** The tab it opens on. The app always opens on Home; the dev page harness mounts other pages. */
  initialTab?: string;
}

/** The refusal key shown when a save did not carry a change that arrived while it was written. */
const SAVE_SUPERSEDED = "be.error.saveSupersededByLaterChange";

export default function Dashboard({ initialTab = "Home" }: DashboardProps): JSX.Element {
  const navigate = useNavigate();
  const {
    hasActiveGame,
    managerName,
    gameState,
    sessionState,
    setGameState,
    setGameActive,
    clearGame,
    isDirty,
    saveCareer,
  } = useGameStore();
  const { t } = useTranslation();
  const { settings, loaded: settingsLoaded, loadSettings } = useSettingsStore();
  const latestGameStateRef = useRef<GameStateData | null>(null);
  latestGameStateRef.current = gameState ?? null;

  // Load settings on mount
  useEffect(() => {
    if (!settingsLoaded) loadSettings();
  }, [settingsLoaded, loadSettings]);
  const [isSaving, setIsSaving] = useState(false);
  const [saveFlash, setSaveFlash] = useState(false);
  const [saveError, setSaveError] = useState<unknown>(null);
  const [isSidebarCollapsed, setIsSidebarCollapsed] = useState(false);
  const [profileNavigation, setProfileNavigation] = useState(() =>
    createDashboardProfileNavigationState(initialTab),
  );
  const [showExitConfirm, setShowExitConfirm] = useState(false);
  const [isExitingToMenu, setIsExitingToMenu] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [visitedOnboardingTabs, setVisitedOnboardingTabs] = useState<Set<string>>(
    new Set<string>(),
  );
  const [activeSaveId, setActiveSaveId] = useState<string | null>(null);
  const [squadListSortState, setSquadListSortState] = useState<SquadListSortState>(
    DEFAULT_SQUAD_LIST_SORT_STATE,
  );
  const [squadListFilters, setSquadListFilters] = useState<SquadListFilters>(
    DEFAULT_SQUAD_LIST_FILTERS,
  );
  const squadFitness = useSquadFitness(gameState);
  const [financeVerdict, setFinanceVerdict] = useState<{
    teamId: string;
    snapshot: TeamFinanceSnapshotData;
  } | null>(null);

  useEffect(() => {
    const teamId = gameState?.manager.team_id;
    if (!gameState || !teamId) {
      setFinanceVerdict(null);
      return;
    }

    let cancelled = false;
    void getFinanceSnapshot(teamId)
      .then(({ snapshot }) => {
        if (!cancelled) {
          setFinanceVerdict({ teamId, snapshot });
        }
      })
      .catch((error) => {
        console.error("Failed to load dashboard finance snapshot:", error);
        if (!cancelled) {
          setFinanceVerdict(null);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [gameState]);
  const loadActiveGameState = useCallback(async () => {
    const [lookup, saveIdResult] = await Promise.all([
      lookUpActiveCareer(),
      getActiveSaveId().then(
        (id) => ({ status: "fulfilled" as const, value: id }),
        () => ({ status: "rejected" as const }),
      ),
    ]);

    if (lookup.kind === "none") return "none" as const;
    if (lookup.kind !== "found") throw lookup.kind === "failed" ? lookup.error : new Error("busy");

    applyExtraTranslations(lookup.state.extra_translations);
    setGameState(lookup.state);
    setActiveSaveId(saveIdResult.status === "fulfilled" ? saveIdResult.value : null);

    if (lookup.route !== "/dashboard") {
      navigate(lookup.route);
    }
    return "found" as const;
  }, [setGameState, navigate]);

  // A screen without a game asks the backend before leaving; "no session" is the only answer that
  // sends the player to the menu, and a failed question is shown, not acted on.
  const hydration = useCareerHydration({
    hasGame: hasActiveGame,
    setGameState,
    setGameActive,
  });
  useEffect(() => {
    if (hydration.status === "none") navigate("/");
  }, [hydration.status, navigate]);

  // Fetch initial state
  useEffect(() => {
    if (!hasActiveGame) return;

    const fetchState = async () => {
      try {
        if ((await loadActiveGameState()) === "none") {
          clearGame();
          navigate("/");
        }
      } catch (err) {
        console.error("Failed to fetch game state:", err);
      }
    };

    fetchState();
  }, [hasActiveGame, loadActiveGameState, clearGame, navigate]);

  // Refresh state when MCP tools mutate game (backend emits "game-state-changed")
  useEffect(() => {
    const unlisten = listen("game-state-changed", async () => {
      try {
        if ((await loadActiveGameState()) === "none") {
          // The backend says the career is gone (an agent exited to the menu).
          clearGame();
          navigate("/");
        }
      } catch (err) {
        // The question failed; the career on screen is still the player's. Keep it.
        console.error("Failed to refresh game state:", err);
      }
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [loadActiveGameState, clearGame, navigate]);

  const isUnemployed = gameState?.manager.team_id === null;
  const todayMatchFixture = gameState ? getTodayMatchFixture(gameState) : null;
  const todayMatchCompetitionName =
    gameState && todayMatchFixture
      ? getFixtureCompetitionName(gameState, todayMatchFixture, t)
      : undefined;
  const hasMatchToday = todayMatchFixture !== null;
  const backgroundPortraitPrewarmKey = gameState
    ? getBackgroundPortraitPrewarmKey(gameState)
    : null;

  useEffect(() => {
    if (!gameState) {
      return;
    }

    console.info("[Dashboard] matchDayStatus", {
      currentDate: gameState.clock.current_date,
      fixtureDate: todayMatchFixture?.date ?? null,
      fixtureId: todayMatchFixture?.id ?? null,
      fixtureStatus: todayMatchFixture?.status ?? null,
      hasMatchToday,
      managerTeamId: gameState.manager.team_id,
      matchMode: settings.default_match_mode,
    });
  }, [gameState, hasMatchToday, settings.default_match_mode, todayMatchFixture]);

  useEffect(() => {
    if (!gameState) {
      setVisitedOnboardingTabs(new Set<string>());
      return;
    }

    setVisitedOnboardingTabs(loadVisitedOnboardingTabs(gameState, undefined, activeSaveId));
  }, [gameState, activeSaveId]);

  useEffect(() => {
    setSquadListSortState(DEFAULT_SQUAD_LIST_SORT_STATE);
    setSquadListFilters(DEFAULT_SQUAD_LIST_FILTERS);
  }, [activeSaveId]);

  useEffect(() => {
    if (!backgroundPortraitPrewarmKey) {
      return;
    }

    const currentGameState = latestGameStateRef.current;
    if (!currentGameState) {
      return;
    }

    return queueBackgroundPortraitPrewarm(currentGameState);
  }, [backgroundPortraitPrewarmKey]);

  useEffect(() => {
    if (!isOnboardingPageTab(profileNavigation.activeTab)) {
      return;
    }

    if (!gameState) {
      return;
    }

    setVisitedOnboardingTabs((currentTabs) => {
      if (currentTabs.has(profileNavigation.activeTab)) {
        return currentTabs;
      }

      const nextTabs = new Set(currentTabs);
      nextTabs.add(profileNavigation.activeTab);
      saveVisitedOnboardingTabs(gameState, nextTabs, undefined, activeSaveId);
      return nextTabs;
    });
  }, [activeSaveId, gameState, profileNavigation.activeTab]);

  // Reset to Home tab if current tab is a club tab and manager is unemployed
  useEffect(() => {
    if (isUnemployed && profileNavigation.activeTab && CLUB_TABS.has(profileNavigation.activeTab)) {
      setProfileNavigation((s) => navigateDashboardProfiles(s, "Home"));
    }
  }, [isUnemployed, profileNavigation.activeTab]);

  // The backend decides this, because it is the same answer
  // `advance_to_next_season` enforces before it will roll the season over.
  // Deriving it here from `competitions[0]` asked whichever competition sorted
  // first — a foreign league on another calendar — so an English career whose
  // season ended in April waited on an Argentine Apertura running to October,
  // the end-of-season screen never appeared, and the player could not continue.
  const seasonComplete = gameState ? isSeasonComplete(gameState) : false;

  // Advance-time hook
  const {
    isAdvancing,
    showContinueMenu,
    setShowContinueMenu,
    showMatchConfirm,
    setShowMatchConfirm,
    matchMode,
    setMatchMode,
    blockerModal,
    setBlockerModal,
    advanceError,
    handleContinue,
    handleConfirmMatch,
    handleSkipToMatchDay,
    digestEntries,
    digestStopReason,
    isDigestVisible,
    isDigestRunning,
    isDigestAborting,
    abortDigest,
    dismissDigest,
    resumeDigest,
    resumeAfterBlocker,
  } = useAdvanceTime(
    setGameState,
    hasMatchToday,
    settings.default_match_mode,
    settingsLoaded,
    isUnemployed ?? false,
    settings.continue_to_next_event,
  );

  // Advance until a chosen date: the dialog, its progress and its result.
  const setShowFiredModal = useGameStore((state) => state.setShowFiredModal);
  const fastForward = useFastForward(
    gameState?.clock.current_date ?? "",
    setGameState,
    useCallback(() => setShowFiredModal(true), [setShowFiredModal]),
    gameState?.career_token,
  );

  const handleSave = useCallback(async () => {
    setIsSaving(true);
    setSaveError(null);
    setSaveFlash(false);
    try {
      // "Saved" only when the file holds everything on screen. A change that arrived while the
      // save was written leaves the screen dirty, and the player is told so rather than shown
      // nothing: they are asked to save again.
      if (await saveCareer()) {
        setSaveFlash(true);
        setTimeout(() => setSaveFlash(false), 2000);
      } else {
        setSaveError(SAVE_SUPERSEDED);
      }
    } catch (err) {
      console.error("Failed to save:", err);
      setSaveError(err);
    } finally {
      setIsSaving(false);
    }
  }, [saveCareer]);

  // Intercept window close to warn about unsaved changes
  const [showCloseConfirm, setShowCloseConfirm] = useState(false);
  const isClosingRef = useRef(false);
  useEffect(() => {
    const appWindow = getCurrentWindow();
    const unlisten = appWindow.onCloseRequested(async (event) => {
      if (isClosingRef.current) return;
      if (isDirty) {
        event.preventDefault();
        setShowCloseConfirm(true);
      }
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [isDirty]);

  const handleCloseQuit = async (save: boolean) => {
    setShowCloseConfirm(false);
    setSaveError(null);
    if (save) {
      try {
        if (!(await saveCareer())) {
          // A later change is not in the file: closing now would drop it, so the window stays open
          // and the player is told why. The next close is intercepted again (the screen is dirty).
          setSaveError(SAVE_SUPERSEDED);
          return;
        }
      } catch (err) {
        console.error("Auto-save on close failed:", err);
        setSaveError(err);
        return;
      }
    }
    isClosingRef.current = true;
    await getCurrentWindow().destroy();
  };

  const MODE_META: Record<MatchModeType, DashboardMatchModeMeta> = {
    live: {
      label: t("continueMenu.goToField"),
      icon: <Gamepad2 className="w-4 h-4" />,
      desc: t("continueMenu.goToFieldDesc"),
    },
    spectator: {
      label: t("continueMenu.watchSpectator"),
      icon: <Eye className="w-4 h-4" />,
      desc: t("continueMenu.watchSpectatorDesc"),
    },
    delegate: {
      label: t("continueMenu.delegateAssistant"),
      icon: <Cpu className="w-4 h-4" />,
      desc: t("continueMenu.delegateAssistantDesc"),
    },
  };

  const currentModeMeta = MODE_META[matchMode];

  function handleNavClick(tab: string): void {
    setProfileNavigation((currentState) => navigateDashboardProfiles(currentState, tab));
  }

  function handleNavigate(tab: string, context?: DashboardNavigateContext): void {
    setProfileNavigation((currentState) => navigateDashboardProfiles(currentState, tab, context));
  }

  function handleBack(): void {
    setProfileNavigation((currentState) => goBackDashboardProfile(currentState));
  }

  const handleExitToMenu = async () => {
    if (isExitingToMenu) {
      return;
    }

    setIsExitingToMenu(true);
    setSaveError(null);
    try {
      await exitToMenu();
      clearGame();
      navigate("/");
    } catch (err) {
      console.error("Failed to exit:", err);
      setSaveError(err);
    } finally {
      setIsExitingToMenu(false);
    }
  };

  function selectPlayer(id: string, options?: PlayerSelectionOptions): void {
    setProfileNavigation((currentState) => selectDashboardPlayer(currentState, id, options));
  }

  function selectTeam(id: string): void {
    setProfileNavigation((currentState) => selectDashboardTeam(currentState, id));
  }

  function handleSearchFocus(): void {
    setSearchOpen(true);
  }

  function handleSearchBlur(): void {
    setTimeout(() => setSearchOpen(false), 200);
  }

  function handleSearchQueryChange(query: string): void {
    setSearchQuery(query);
  }

  function handleSelectSearchPlayer(playerId: string): void {
    setProfileNavigation((currentState) => openDashboardSearchPlayer(currentState, playerId));
    setSearchQuery("");
  }

  function handleSelectSearchTeam(teamId: string): void {
    setProfileNavigation((currentState) => openDashboardSearchTeam(currentState, teamId));
    setSearchQuery("");
  }

  function handleToggleContinueMenu(): void {
    setShowContinueMenu(!showContinueMenu);
  }

  function handleOpenFastForward(): void {
    setShowContinueMenu(false);
    fastForward.open();
  }

  function handleSelectMatchMode(mode: MatchModeType): void {
    setMatchMode(mode);
    setShowContinueMenu(false);
  }

  function handleNavigateSettings(): void {
    navigate("/settings", { state: { from: "/dashboard" } });
  }

  const clubStanding = useClubLeagueStanding(
    gameState?.manager.team_id ?? "",
    gameState?.clock.current_date ?? "",
  );

  if (!gameState) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-page">
        <div className="flex flex-col items-center gap-3">
          <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-700 border-t-transparent motion-reduce:animate-none" />
          <span className="font-heading text-body uppercase tracking-label text-fg-muted">
            {t("dashboard.loading")}
          </span>
        </div>
      </div>
    );
  }

  const currentDate = formatDateFull(gameState.clock.current_date, settings.language);
  const currentDateShort = formatDate(gameState.clock.current_date, settings.language);
  const unreadMessagesCount =
    sessionState?.unread_messages_count ?? getUnreadMessagesCount(gameState);
  const myTeamName = getManagerTeamName(gameState);
  const myCompetitionName = clubCompetitionLabel(gameState, clubStanding.standing, t);
  const searchResults = getDashboardSearchResults(gameState, searchQuery);
  const currentFinanceVerdict =
    financeVerdict?.teamId === gameState.manager.team_id ? financeVerdict.snapshot : null;
  const dashboardAlerts = getDashboardAlerts(
    gameState,
    hasMatchToday,
    t,
    currentFinanceVerdict,
    squadFitness,
  );
  const hasProfileHistory = hasDashboardProfileHistory(profileNavigation);
  const activeTabLabel = TAB_TRANSLATION_KEYS[profileNavigation.activeTab]
    ? t(TAB_TRANSLATION_KEYS[profileNavigation.activeTab])
    : profileNavigation.activeTab;
  const headerTitle =
    openProfileTitle(profileNavigation, gameState) ??
    (profileNavigation.selectedPlayerId !== null ? t("common.player") : activeTabLabel);
  const dashboardTabContentModel = createDashboardTabContentModel({
    activeTab: profileNavigation.activeTab,
    gameState,
    seasonComplete,
    visitedOnboardingTabs,
    squadListSortState,
    squadListFilters,
    initialMessageId: profileNavigation.initialMessageId,
    handlers: {
      onSelectPlayer: selectPlayer,
      onSelectTeam: selectTeam,
      onGameUpdate: setGameState,
      onNavigate: handleNavigate,
      onSquadListSortChange: setSquadListSortState,
      onSquadListFiltersChange: setSquadListFilters,
    },
  });

  if (!hasActiveGame && hydration.status !== "ready") {
    return (
      <CareerLoadState
        status={hydration.status}
        onRetry={hydration.retry}
        onBackToMenu={() => navigate("/")}
      />
    );
  }

  return (
    <div className="flex min-h-screen bg-page">
      <DashboardSidebar
        activeTab={profileNavigation.activeTab}
        collapsed={isSidebarCollapsed}
        onNavClick={handleNavClick}
        onToggleCollapse={() => {
          setIsSidebarCollapsed((currentValue) => !currentValue);
        }}
        unreadMessagesCount={unreadMessagesCount}
        todayHasMatch={hasMatchToday}
        managerName={managerName}
        teamName={myTeamName}
        competitionName={myCompetitionName}
        onNavigateSettings={handleNavigateSettings}
        isUnemployed={isUnemployed ?? false}
        onExitClick={() => {
          if (!isExitingToMenu) {
            setShowExitConfirm(true);
          }
        }}
      />

      <DashboardOverlays
        blockerModal={blockerModal}
        currentModeMeta={currentModeMeta}
        isAdvancing={isAdvancing}
        handleConfirmMatch={handleConfirmMatch}
        handleExitToMenu={handleExitToMenu}
        handleNavigate={handleNavigate}
        handleCloseQuit={handleCloseQuit}
        isExitingToMenu={isExitingToMenu}
        matchMode={matchMode}
        setBlockerModal={setBlockerModal}
        setShowCloseConfirm={setShowCloseConfirm}
        setShowExitConfirm={setShowExitConfirm}
        setShowMatchConfirm={setShowMatchConfirm}
        showCloseConfirm={showCloseConfirm}
        showExitConfirm={showExitConfirm}
        showMatchConfirm={showMatchConfirm}
        teams={gameState.teams}
        todayMatchFixture={todayMatchFixture}
        todayMatchCompetitionName={todayMatchCompetitionName}
        digestEntries={digestEntries}
        digestStopReason={digestStopReason}
        isDigestVisible={isDigestVisible}
        isDigestRunning={isDigestRunning}
        isDigestAborting={isDigestAborting}
        onDigestContinueAfterBlocker={resumeAfterBlocker}
        onDigestResume={resumeDigest}
        onDismissDigest={dismissDigest}
        onDigestStop={abortDigest}
      />
      <FastForwardDialog
        state={fastForward}
        reportNavigation={reportNavigation(handleNavigate, fastForward.close)}
      />
      <FiredModal />

      {/* Main Content Area */}
      {/* min-w-0: a wide page (a table) must not widen <main>, and with it the window (layout rule L1). */}
      <main className="flex h-screen min-w-0 flex-1 flex-col overflow-hidden">
        {saveError !== null ? (
          <p
            role="alert"
            className="m-3 rounded-lg border border-line bg-warning-tint px-4 py-3 text-body text-warning"
          >
            {failureText(saveError)}
          </p>
        ) : null}
        {advanceError ? (
          <p
            role="alert"
            className="m-3 rounded-lg border border-line bg-warning-tint px-4 py-3 text-body text-warning"
          >
            {advanceError}
          </p>
        ) : null}
        <DashboardHeader
          title={headerTitle}
          currentDate={currentDate}
          currentDateShort={currentDateShort}
          hasProfileHistory={hasProfileHistory}
          hasMatchToday={hasMatchToday}
          isAdvancing={isAdvancing}
          isSaving={isSaving}
          matchMode={matchMode}
          matchedPlayers={searchResults.matchedPlayers}
          matchedTeams={searchResults.matchedTeams}
          modeMeta={MODE_META}
          onBack={handleBack}
          onContinue={handleContinue}
          onSave={handleSave}
          onSearchBlur={handleSearchBlur}
          onSearchFocus={handleSearchFocus}
          onSearchQueryChange={handleSearchQueryChange}
          onSelectMatchMode={handleSelectMatchMode}
          onSelectSearchPlayer={handleSelectSearchPlayer}
          onSelectSearchTeam={handleSelectSearchTeam}
          onSkipToMatchDay={handleSkipToMatchDay}
          onFastForward={handleOpenFastForward}
          onSimulateThreeMonths={() => fastForward.open({ days: 90, policy: "to_target_date" })}
          onOpenLastReport={fastForward.lastRun ? fastForward.openReport : undefined}
          onToggleContinueMenu={handleToggleContinueMenu}
          saveFlash={saveFlash}
          searchOpen={searchOpen}
          searchQuery={searchQuery}
          seasonComplete={seasonComplete}
          showContinueMenu={showContinueMenu}
          isUnemployed={isUnemployed ?? false}
          teams={gameState.teams}
        />

        <DashboardWorkspaceContent
          dashboardAlerts={dashboardAlerts}
          gameState={gameState}
          profileNavigation={profileNavigation}
          dashboardTabContentModel={dashboardTabContentModel}
          contentLabel={headerTitle}
          onNavigate={handleNavigate}
          onSelectPlayer={selectPlayer}
          onSelectTeam={selectTeam}
          onGameUpdate={setGameState}
          isUnemployed={isUnemployed ?? false}
        />
      </main>
    </div>
  );
}
