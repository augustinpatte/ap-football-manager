import { useRatingTiers } from "../../hooks/useRatingTiers";
import { ratingTierClass } from "../../lib/ratingTier";
import { useContractRiskLevels } from "../../hooks/useContractWarningStages";
import { useId, useMemo, useRef, useState } from "react";
import type {
  GameStateData,
  PlayerData,
  PlayerSelectionOptions,
  TeamData,
} from "../../store/gameStore";
import {
  Badge,
  Card,
  ProgressBar,
  Select,
  CountryFlag,
  PlayerAvatar,
  InjuryBadge,
  SuspensionBadge,
} from "../ui";
import {
  AlertTriangle,
  MoreVertical,
  Repeat,
  RotateCcw,
  TimerOff,
  Trash2,
  Users,
} from "lucide-react";
import { TraitList } from "../TraitBadge";
import {
  calcAge,
  contractExpiryLabel,
  getPlayerOvr,
  getContractRiskBadgeVariant,
  getContractYearsRemaining,
  positionBadgeVariant,
} from "../../lib/helpers";
import {
  canDelegateToYouthAcademy,
  isFirstTeamSquadPlayer,
  isMatchDayEligible,
  isUnregisteredPlayer,
} from "../../lib/playerSquad";
import { seniorListMenuItems } from "./seniorListActions";
import { getInjurySeverity, resolveInjuryName } from "../../lib/injury";
import { useTranslation } from "react-i18next";
import { userErrorText } from "../../utils/errorMessage";
import ContextMenu, { type ContextMenuHandle } from "../ContextMenu";
import { clearContractExitIntent, setContractExitIntent } from "../../services/contractService";
import { setPlayerSquadRole, setStartingXi } from "../../services/squadService";
import { toggleLoanList, toggleTransferList } from "../../services/transfersService";
import { setPlayerProtected } from "../../services/staffService";
import {
  buildActivePositionMap,
  buildRoleCoverageSummary,
  buildDemoteFromStartingXi,
  getBestRoleForFormation,
  getCurrentPosition,
  buildPitchRows,
  buildPitchSlotRows,
  buildPromoteToStartingXi,
  buildStartingXIIds,
  getPreferredPositions,
  getSquadTacticalFit,
  isPlayerOutOfPosition,
  translatePositionAbbreviation,
} from "./SquadTab.helpers";
import {
  CORE_POSITIONS,
  naturalPositionOf,
  normalisePosition,
  positionGroupRank,
  positionSortRank,
} from "../../lib/positions";
import { findTacticsPresetBySetup } from "../tactics/TacticsTab.helpers";
import {
  buildDelegateToYouthAcademyMenuItem,
  buildDividerMenuItem,
  buildToggleLoanListMenuItem,
  buildToggleSaleProtectionMenuItem,
  buildToggleTransferListMenuItem,
  buildViewProfileMenuItem,
} from "../playerActions/playerContextMenuItems";
import { useSettingsStore } from "../../store/settingsStore";
import { SquadColumnChooser } from "./SquadColumnChooser";
import { SquadTableHeader } from "./SquadTableHeader";
import {
  type HideableSquadColumnId,
  hiddenSquadColumns,
  sortKeyAfterHiding,
  toggleHiddenSquadColumn,
} from "./squadColumns";
import {
  DEFAULT_SQUAD_LIST_FILTERS,
  DEFAULT_SQUAD_LIST_SORT_STATE,
  type SquadListFilters,
  type SquadListSortKey,
  type SquadListSortState,
  type SquadStatusFilter,
} from "./SquadRosterView.state";

interface SquadRosterViewProps {
  players: PlayerData[];
  team: TeamData;
  clockDate: string;
  onSelectPlayer: (id: string, options?: PlayerSelectionOptions) => void;
  onMutationComplete?: (g: GameStateData) => void;
  sortState?: SquadListSortState;
  onSortStateChange?: (sortState: SquadListSortState) => void;
  /** Held by the dashboard so they survive a visit to a profile; local when absent. */
  filters?: SquadListFilters;
  onFiltersChange?: (filters: SquadListFilters) => void;
  /** Players the assistant may never sell (the delegation list), to mark and toggle in the menu. */
  protectedPlayerIds?: string[];
}

export default function SquadRosterView({
  players,
  team,
  clockDate,
  onSelectPlayer,
  onMutationComplete,
  sortState,
  onSortStateChange,
  filters,
  onFiltersChange,
  protectedPlayerIds,
}: SquadRosterViewProps) {
  const tierOf = useRatingTiers();
  const { t, i18n } = useTranslation();
  // Ties each visible filter label to its control, so the control is announced by that label.
  const searchInputId = useId();
  const positionFilterId = useId();
  const statusFilterId = useId();
  const [localFilters, setLocalFilters] = useState<SquadListFilters>(DEFAULT_SQUAD_LIST_FILTERS);
  const activeFilters = filters ?? localFilters;
  const { search: playerSearch, position: positionFilter, status: statusFilter } = activeFilters;
  const updateFilters = (changes: Partial<SquadListFilters>) => {
    const next = { ...activeFilters, ...changes };
    if (onFiltersChange) onFiltersChange(next);
    else setLocalFilters(next);
  };
  const [localSortState, setLocalSortState] = useState<SquadListSortState>(
    DEFAULT_SQUAD_LIST_SORT_STATE,
  );
  const [contractActionPlayerId, setContractActionPlayerId] = useState<string | null>(null);
  const [contractActionError, setContractActionError] = useState<string | null>(null);
  const menuRefs = useRef<Map<string, ContextMenuHandle>>(new Map());
  const [openMenuPlayerId, setOpenMenuPlayerId] = useState<string | null>(null);

  // Players the club has left off its senior list stay in the table (they are under contract and
  // can be registered or sold) but are not match-day eligible, so no lineup logic picks them.
  const roster = players
    .filter((player) => isFirstTeamSquadPlayer(player) || isUnregisteredPlayer(player))
    .sort(
      (a, b) =>
        positionGroupRank(a.position) - positionGroupRank(b.position) ||
        getPlayerOvr(b) - getPlayerOvr(a),
    );

  const playersById = useMemo(() => new Map(roster.map((player) => [player.id, player])), [roster]);
  const riskLevelOf = useContractRiskLevels(roster, clockDate);

  const available = roster.filter(isMatchDayEligible);
  const formation = team.formation || "4-4-2";
  const activePlayStyle = team.play_style || "Balanced";
  const currentPreset = findTacticsPresetBySetup(formation, activePlayStyle);
  const startingXiIds = useMemo(
    () => buildStartingXIIds(available, team.starting_xi_ids || [], formation),
    [available, team.starting_xi_ids, formation],
  );
  const pitchSlotRows = buildPitchSlotRows(buildPitchRows(formation), startingXiIds, playersById);
  const xiActivePosition = buildActivePositionMap(pitchSlotRows);
  const xiIds = useMemo(() => new Set(startingXiIds), [startingXiIds]);
  const roleCoverage = useMemo(
    () => buildRoleCoverageSummary(available, startingXiIds, formation),
    [available, startingXiIds, formation],
  );
  const rolesNeedingCover = useMemo(
    () =>
      new Set(
        roleCoverage
          .filter((coverage) => coverage.status !== "covered")
          .map((coverage) => coverage.role),
      ),
    [roleCoverage],
  );
  const activeSortState = sortState ?? localSortState;
  const sortKey = activeSortState.sortKey;
  const sortDir = activeSortState.sortDir;

  const updateSortState = (nextSortState: SquadListSortState) => {
    if (onSortStateChange) {
      onSortStateChange(nextSortState);
      return;
    }

    setLocalSortState(nextSortState);
  };

  // The columns the player hid, kept in the settings so they stay hidden across launches.
  const hiddenStored = useSettingsStore((state) => state.settings.squad_hidden_columns);
  const updateSettings = useSettingsStore((state) => state.updateSettings);
  const hidden = useMemo(() => hiddenSquadColumns(hiddenStored ?? []), [hiddenStored]);
  const shows = (column: HideableSquadColumnId) => !hidden.has(column);

  const saveHiddenColumns = (next: string[]) => {
    void updateSettings({ squad_hidden_columns: next });
    // Rows must not stay ordered by a column the player can no longer see.
    if (sortKeyAfterHiding(sortKey, hiddenSquadColumns(next)) !== sortKey) {
      updateSortState(DEFAULT_SQUAD_LIST_SORT_STATE);
    }
  };

  const toggleSort = (key: SquadListSortKey) => {
    if (sortKey === key) {
      updateSortState({
        sortKey,
        sortDir: sortDir === "asc" ? "desc" : "asc",
      });
      return;
    }

    // Sensible starting direction per column: OVR, condition, morale default
    // to desc (higher first); everything else defaults to asc.
    const descByDefault: SquadListSortKey[] = ["ovr", "condition", "morale"];
    updateSortState({
      sortKey: key,
      sortDir: descByDefault.includes(key) ? "desc" : "asc",
    });
  };

  const isOutOfPosition = (player: PlayerData): boolean => {
    return (
      xiIds.has(player.id) &&
      isPlayerOutOfPosition(player, getCurrentPosition(player, xiActivePosition))
    );
  };

  const getTacticalFit = (player: PlayerData) => {
    return getSquadTacticalFit(player, getCurrentPosition(player, xiActivePosition));
  };

  const matchesFilters = (player: PlayerData): boolean => {
    const inXI = xiIds.has(player.id);
    const currentPos = normalisePosition(getCurrentPosition(player, xiActivePosition));
    const preferredPositions = getPreferredPositions(player);
    const search = playerSearch.trim().toLowerCase();

    if (search) {
      const searchable = [
        player.full_name,
        player.match_name,
        currentPos,
        ...preferredPositions,
        ...preferredPositions.map((position) => translatePositionAbbreviation(t, position)),
      ]
        .join(" ")
        .toLowerCase();
      if (!searchable.includes(search)) return false;
    }

    if (
      positionFilter !== "All" &&
      currentPos !== positionFilter &&
      !preferredPositions.includes(positionFilter)
    ) {
      return false;
    }

    switch (statusFilter) {
      case "xi":
        return inXI;
      case "bench":
        return !inXI;
      case "naturalFit":
        return getTacticalFit(player) === "natural";
      case "needsCover":
        return rolesNeedingCover.has(getBestRoleForFormation(player, formation));
      case "outOfPosition":
        return isOutOfPosition(player);
      case "injured":
        return Boolean(player.injury);
      default:
        return true;
    }
  };

  const filteredRoster = useMemo(() => {
    const list = roster.filter((player) => matchesFilters(player));

    // Fit-tier rank: lower is a better fit. Non-XI players sort as -1 so
    // they cluster together separately from XI-tiered rows.
    const fitRank = (player: PlayerData): number => {
      if (!xiIds.has(player.id)) return -1;
      const fit = getTacticalFit(player);
      return fit === "natural" ? 0 : fit === "adapted" ? 1 : 2;
    };

    // Contract-remaining rank for sorting: sooner-expiring first when asc.
    // Missing contract_end sorts last.
    const contractRank = (player: PlayerData): string => player.contract_end ?? "9999-99-99";

    const sorted = [...list].sort((a, b) => {
      switch (sortKey) {
        case "jersey":
          return (a.jersey_number ?? 999) - (b.jersey_number ?? 999);
        case "name":
          return a.full_name.localeCompare(b.full_name);
        case "pos": {
          // XI-first, then football-canonical natural_position order, then
          // OVR desc. This is the default landing view: starters cluster on
          // top, sorted by where they play; strongest at each slot rises.
          const aXi = xiIds.has(a.id) ? 0 : 1;
          const bXi = xiIds.has(b.id) ? 0 : 1;
          if (aXi !== bXi) return aXi - bXi;

          const aRank = positionSortRank(naturalPositionOf(a));
          const bRank = positionSortRank(naturalPositionOf(b));
          if (aRank !== bRank) return aRank - bRank;

          return getPlayerOvr(b) - getPlayerOvr(a);
        }
        case "fit":
          return fitRank(a) - fitRank(b);
        case "age":
          return calcAge(a.date_of_birth) - calcAge(b.date_of_birth);
        case "condition":
          return a.condition - b.condition;
        case "morale":
          return a.morale - b.morale;
        case "ovr":
          return getPlayerOvr(a) - getPlayerOvr(b);
        case "contract":
          return contractRank(a).localeCompare(contractRank(b));
        default:
          return 0;
      }
    });

    return sortDir === "desc" ? sorted.reverse() : sorted;
  }, [
    formation,
    playerSearch,
    positionFilter,
    roleCoverage,
    roster,
    sortDir,
    sortKey,
    startingXiIds,
    statusFilter,
    t,
    xiActivePosition,
    xiIds,
  ]);

  const hasActiveFilters =
    playerSearch.trim().length > 0 || positionFilter !== "All" || statusFilter !== "all";
  const starterCount = startingXiIds.length;
  const benchCount = Math.max(roster.length - starterCount, 0);
  const naturalFitCount = roster.filter((player) => getTacticalFit(player) === "natural").length;
  const outOfPositionCount = roster.filter((player) => isOutOfPosition(player)).length;
  const injuredCount = roster.filter((player) => player.injury).length;
  const thinCoverageCount = roleCoverage.filter((coverage) => coverage.status !== "covered").length;

  const persistStartingXi = async (playerIds: string[]): Promise<void> => {
    const updated = await setStartingXi(playerIds);
    onMutationComplete?.(updated);
  };

  const updateContractExitIntent = async (
    playerId: string,
    shouldLetExpire: boolean,
  ): Promise<void> => {
    setContractActionPlayerId(playerId);
    setContractActionError(null);

    try {
      const result = shouldLetExpire
        ? await setContractExitIntent(playerId, "manager_squad_action")
        : await clearContractExitIntent(playerId);
      onMutationComplete?.(result.game);
    } catch (error) {
      setContractActionError(userErrorText(error, t));
    } finally {
      setContractActionPlayerId(null);
    }
  };

  const updateSquadPlanning = async (
    playerId: string,
    action: "promote" | "demote",
  ): Promise<void> => {
    const nextXiIds =
      action === "promote"
        ? buildPromoteToStartingXi(startingXiIds, playersById, formation, playerId)
        : buildDemoteFromStartingXi(startingXiIds, available, formation, playerId);

    if (!nextXiIds || nextXiIds.join(",") === startingXiIds.join(",")) {
      return;
    }

    try {
      await persistStartingXi(nextXiIds);
    } catch (error) {
      setContractActionError(userErrorText(error, t));
    }
  };

  const renderPreferredPositionMeta = (player: PlayerData) => (
    <div className="flex items-center gap-1.5 flex-wrap">
      {getPreferredPositions(player).map((position, index) => (
        <Badge
          key={`${player.id}-${position}`}
          variant={index === 0 ? positionBadgeVariant(position) : "neutral"}
          size="sm"
        >
          {translatePositionAbbreviation(t, position)}
        </Badge>
      ))}
    </div>
  );

  return (
    <div className="flex flex-col gap-4">
      <Card>
        <div className="p-4 grid grid-cols-1 lg:grid-cols-[minmax(0,1.3fr)_220px_220px_auto] gap-3 items-end">
          <div>
            <label
              htmlFor={searchInputId}
              className="text-xs font-heading font-bold uppercase tracking-wider text-gray-500 dark:text-gray-400 mb-2 block"
            >
              {t("common.search")}
            </label>
            <input
              id={searchInputId}
              type="text"
              value={playerSearch}
              onChange={(event) => updateFilters({ search: event.target.value })}
              placeholder={t("squad.filterPlayers")}
              className="w-full rounded-lg border border-gray-200 dark:border-navy-600 bg-white dark:bg-navy-800 px-3 py-2 text-sm text-gray-700 dark:text-gray-200 placeholder:text-gray-400 dark:placeholder:text-gray-500 focus:outline-none focus:ring-2 focus:ring-primary-500/30"
            />
          </div>
          <div>
            <label
              htmlFor={positionFilterId}
              className="text-xs font-heading font-bold uppercase tracking-wider text-gray-500 dark:text-gray-400 mb-2 block"
            >
              {t("squad.pos")}
            </label>
            <Select
              id={positionFilterId}
              value={positionFilter}
              onChange={(event) => updateFilters({ position: event.target.value })}
              fullWidth
            >
              <option value="All">{t("common.all")}</option>
              {CORE_POSITIONS.map((position) => (
                <option key={position} value={position}>
                  {translatePositionAbbreviation(t, position)}
                </option>
              ))}
            </Select>
          </div>
          <div>
            <label
              htmlFor={statusFilterId}
              className="text-xs font-heading font-bold uppercase tracking-wider text-gray-500 dark:text-gray-400 mb-2 block"
            >
              {t("common.status")}
            </label>
            <Select
              id={statusFilterId}
              value={statusFilter}
              onChange={(event) =>
                updateFilters({ status: event.target.value as SquadStatusFilter })
              }
              fullWidth
            >
              <option value="all">{t("common.allPlayers")}</option>
              <option value="xi">{t("preMatch.startingXI")}</option>
              <option value="bench">{t("preMatch.substitutes")}</option>
              <option value="naturalFit">{t("squad.naturalFit")}</option>
              <option value="needsCover">{t("squad.needsCover")}</option>
              <option value="outOfPosition">{t("squad.outOfPosition")}</option>
              <option value="injured">{t("common.injured")}</option>
            </Select>
          </div>
          <div className="flex items-end gap-2">
            <button
              type="button"
              onClick={() => {
                updateFilters(DEFAULT_SQUAD_LIST_FILTERS);
              }}
              disabled={!hasActiveFilters}
              className={`px-3 py-2 rounded-lg text-xs font-heading font-bold uppercase tracking-wider transition-all ${
                hasActiveFilters
                  ? "bg-gray-100 dark:bg-navy-700 text-gray-600 dark:text-gray-300 hover:bg-gray-200 dark:hover:bg-navy-600"
                  : "bg-gray-100 dark:bg-navy-700 text-gray-400 cursor-not-allowed"
              }`}
            >
              {t("common.clear")}
            </button>
            <SquadColumnChooser
              hidden={hidden}
              onToggle={(id) => saveHiddenColumns(toggleHiddenSquadColumn(hiddenStored ?? [], id))}
              onShowAll={() => saveHiddenColumns([])}
            />
          </div>
        </div>
        <div className="px-4 pb-4 flex flex-wrap gap-2">
          <Badge variant="primary" size="sm">
            {starterCount} {t("squad.starter")}
          </Badge>
          <Badge variant="neutral" size="sm">
            {benchCount} {t("squad.benchOption")}
          </Badge>
          <Badge variant="success" size="sm">
            {naturalFitCount} {t("squad.naturalFit")}
          </Badge>
          <Badge variant={thinCoverageCount > 0 ? "accent" : "success"} size="sm">
            {thinCoverageCount} {t("squad.needsCover")}
          </Badge>
          <Badge variant={outOfPositionCount > 0 ? "danger" : "success"} size="sm">
            {outOfPositionCount} {t("squad.outOfPosition")}
          </Badge>
          <Badge variant={injuredCount > 0 ? "danger" : "neutral"} size="sm">
            {injuredCount} {t("common.injured")}
          </Badge>
          <Badge variant="primary" size="sm">
            {filteredRoster.length} {t("squad.playersLabel")}
          </Badge>
        </div>
      </Card>

      <Card>
        <div className="p-4 border-b border-gray-100 dark:border-navy-600 bg-linear-to-r from-navy-700 to-navy-800 rounded-t-xl">
          <h3 className="text-sm font-heading font-bold text-white uppercase tracking-wide flex items-center gap-2">
            <Users className="w-4 h-4 text-accent-400" />
            {t("squad.title", { team: team.name })}
          </h3>
          <p className="text-xs text-gray-400 mt-0.5">
            {filteredRoster.length} / {roster.length} {t("squad.playersLabel")}
          </p>
          <p className="text-xs text-gray-400 mt-1">
            {t("squad.currentPlan")}: {formation} /{" "}
            {currentPreset
              ? t(`tactics.presetNames.${currentPreset.id}`, currentPreset.id)
              : t(`common.playStyles.${activePlayStyle}`, activePlayStyle)}
          </p>
          <div className="mt-3 flex flex-col gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-xs font-heading font-bold uppercase tracking-wider text-gray-300">
                {t("squad.coverageTitle")}
              </span>
              <Badge variant={thinCoverageCount > 0 ? "danger" : "success"} size="sm">
                {thinCoverageCount > 0
                  ? t("squad.coverageNeedsAttention", {
                      count: thinCoverageCount,
                    })
                  : t("squad.coverageStable")}
              </Badge>
            </div>
            <div className="flex flex-wrap gap-2">
              {roleCoverage.map((coverage) => (
                <Badge
                  key={coverage.role}
                  variant={
                    coverage.status === "covered"
                      ? "success"
                      : coverage.status === "thin"
                        ? "accent"
                        : "danger"
                  }
                  size="sm"
                  className="gap-1"
                >
                  <span>{translatePositionAbbreviation(t, coverage.role)}</span>
                  <span>
                    {t("squad.coverageBadge", {
                      starters: coverage.naturalStarters,
                      required: coverage.requiredSlots,
                      bench: coverage.benchOptions,
                    })}
                  </span>
                </Badge>
              ))}
            </div>
          </div>
        </div>
        <div className="relative overflow-x-auto">
          <table className="w-full text-left border-collapse">
            <thead>
              <SquadTableHeader
                hidden={hidden}
                sortKey={sortKey}
                sortDir={sortDir}
                onSort={toggleSort}
              />
            </thead>
            <tbody className="divide-y divide-gray-100 dark:divide-navy-600">
              {filteredRoster.map((player) => {
                const inXI = xiIds.has(player.id);
                const currentPos = getCurrentPosition(player, xiActivePosition);
                const ovr = getPlayerOvr(player);
                const age = calcAge(player.date_of_birth);
                const wrongPos = inXI && isOutOfPosition(player);
                const tacticalFit = getTacticalFit(player);
                const contractRiskLevel = riskLevelOf(player.id);
                const contractRiskLabel =
                  contractRiskLevel === "critical"
                    ? t("finances.contractRiskCritical")
                    : contractRiskLevel === "warning"
                      ? t("finances.contractRiskWarning")
                      : t("finances.contractRiskStable");
                const hasLetExpireIntent =
                  player.morale_core?.renewal_state?.exit_intent?.kind === "let_expire";
                const isContractActionSubmitting = contractActionPlayerId === player.id;

                const injurySeverity = player.injury
                  ? getInjurySeverity(player.injury.days_remaining)
                  : null;
                const injuryDotClass =
                  injurySeverity === "major"
                    ? "bg-red-500"
                    : injurySeverity === "serious"
                      ? "bg-orange-400"
                      : injurySeverity === "moderate"
                        ? "bg-amber-400"
                        : injurySeverity === "minor"
                          ? "bg-yellow-400"
                          : null;
                const rowBorderClass = player.injury
                  ? injurySeverity === "major" || injurySeverity === "serious"
                    ? "border-l-2 border-l-red-500"
                    : "border-l-2 border-l-amber-400"
                  : contractRiskLevel === "critical"
                    ? "border-l-2 border-l-orange-500"
                    : contractRiskLevel === "warning"
                      ? "border-l-2 border-l-yellow-400"
                      : "";
                const hasUrgentItems = Boolean(player.injury) || contractRiskLevel !== "stable";

                const contextItems = [
                  ...(player.injury
                    ? [
                        {
                          type: "label" as const,
                          label: `${resolveInjuryName(player.injury.name, t)} — ${t("playerProfile.injuryDaysShort", { count: player.injury.days_remaining })}`,
                          icon: <AlertTriangle className="w-3.5 h-3.5" />,
                        },
                        buildDividerMenuItem(),
                      ]
                    : []),
                  buildViewProfileMenuItem(t, () => onSelectPlayer(player.id)),
                  inXI
                    ? {
                        label: t("squad.sendToBench"),
                        icon: <RotateCcw className="w-4 h-4" />,
                        disabled:
                          available.filter((candidate) => !xiIds.has(candidate.id)).length === 0,
                        onClick: () => {
                          void updateSquadPlanning(player.id, "demote");
                        },
                      }
                    : {
                        label: t("squad.makeStarter"),
                        icon: <Users className="w-4 h-4" />,
                        disabled: !isMatchDayEligible(player),
                        onClick: () => {
                          void updateSquadPlanning(player.id, "promote");
                        },
                      },
                  buildDividerMenuItem(),
                  {
                    label: t("common.renewContract"),
                    icon: <Repeat className="w-4 h-4" />,
                    urgent: contractRiskLevel !== "stable",
                    disabled: !player.contract_end,
                    onClick: () =>
                      onSelectPlayer(player.id, {
                        openRenewal: true,
                      }),
                  },
                  hasLetExpireIntent
                    ? {
                        label: t("playerProfile.reopenContractTalks"),
                        icon: <RotateCcw className="w-4 h-4" />,
                        disabled: !player.contract_end || isContractActionSubmitting,
                        onClick: () => {
                          void updateContractExitIntent(player.id, false);
                        },
                      }
                    : {
                        label: t("playerProfile.letContractExpire"),
                        icon: <TimerOff className="w-4 h-4" />,
                        disabled: !player.contract_end || isContractActionSubmitting,
                        onClick: () => {
                          void updateContractExitIntent(player.id, true);
                        },
                      },
                  {
                    label: t("playerProfile.terminateContract"),
                    icon: <Trash2 className="w-4 h-4" />,
                    danger: true,
                    disabled: !player.contract_end,
                    onClick: () =>
                      onSelectPlayer(player.id, {
                        openTermination: true,
                      }),
                  },
                  buildDividerMenuItem(),
                  buildToggleTransferListMenuItem(t, player.transfer_listed, async () => {
                    try {
                      const updated = await toggleTransferList(player.id);
                      onMutationComplete?.(updated);
                    } catch {
                      return;
                    }
                  }),
                  buildToggleSaleProtectionMenuItem(
                    t,
                    protectedPlayerIds?.includes(player.id) ?? false,
                    async () => {
                      try {
                        const updated = await setPlayerProtected(
                          player.id,
                          !(protectedPlayerIds?.includes(player.id) ?? false),
                        );
                        onMutationComplete?.(updated);
                      } catch (error) {
                        setContractActionError(userErrorText(error, t));
                      }
                    },
                  ),
                  buildToggleLoanListMenuItem(t, player.loan_listed, async () => {
                    try {
                      const updated = await toggleLoanList(player.id);
                      onMutationComplete?.(updated);
                    } catch {
                      return;
                    }
                  }),
                  ...seniorListMenuItems(t, player, (role) => {
                    void (async () => {
                      try {
                        onMutationComplete?.(await setPlayerSquadRole(player.id, role));
                      } catch (error) {
                        setContractActionError(userErrorText(error, t));
                      }
                    })();
                  }),
                  ...(canDelegateToYouthAcademy(player)
                    ? [
                        buildDelegateToYouthAcademyMenuItem(t, async () => {
                          try {
                            const updated = await setPlayerSquadRole(player.id, "Youth");
                            onMutationComplete?.(updated);
                          } catch {
                            return;
                          }
                        }),
                      ]
                    : []),
                ];

                return (
                  <ContextMenu
                    items={contextItems}
                    key={player.id}
                    ref={(handle) => {
                      if (handle) menuRefs.current.set(player.id, handle);
                      else menuRefs.current.delete(player.id);
                    }}
                    onOpenChange={(open) => {
                      setOpenMenuPlayerId((prev) => {
                        if (open) return player.id;
                        return prev === player.id ? null : prev;
                      });
                    }}
                  >
                    <tr
                      onClick={() => onSelectPlayer(player.id)}
                      title={inXI ? t("squad.startingXi") : undefined}
                      className={`hover:bg-primary-500/5 dark:hover:bg-navy-700 transition-colors group cursor-pointer ${inXI ? "border-l-4 border-l-primary-500" : rowBorderClass}`}
                    >
                      {shows("jersey") && (
                        <td className="py-2.5 px-4 tabular-nums text-sm font-medium text-gray-600 dark:text-gray-400">
                          {player.jersey_number ?? "—"}
                        </td>
                      )}
                      {/* Name: avatar + injury dot + name + country flag */}
                      <td className="py-2.5 px-4">
                        <div className="flex items-center gap-3">
                          <PlayerAvatar player={player} />
                          <div className="min-w-0 flex items-center gap-1.5">
                            {injuryDotClass && (
                              <span
                                className={`inline-block h-1.5 w-1.5 shrink-0 rounded-full ${injuryDotClass}`}
                                title={
                                  player.injury
                                    ? resolveInjuryName(player.injury.name, t)
                                    : undefined
                                }
                              />
                            )}
                            {/* The row is clickable for the mouse; this button is the same action for the
                                keyboard and screen readers, so it stops the click reaching the row. */}
                            <button
                              type="button"
                              onClick={(event) => {
                                event.stopPropagation();
                                onSelectPlayer(player.id);
                              }}
                              className="truncate rounded text-left font-semibold text-body text-fg group-hover:text-positive transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page"
                            >
                              {player.match_name}
                            </button>
                            <CountryFlag
                              code={player.nationality}
                              className="text-sm leading-none shrink-0"
                            />
                            {isUnregisteredPlayer(player) && (
                              <span title={t("squad.notRegisteredHint")}>
                                <Badge variant="neutral" size="sm">
                                  {t("squad.notRegistered")}
                                </Badge>
                                <span className="sr-only">{t("squad.notRegisteredHint")}</span>
                              </span>
                            )}
                          </div>
                        </div>
                      </td>
                      {/* Position badges: natural + alternates */}
                      {shows("pos") && (
                        <td className="py-2.5 px-4">{renderPreferredPositionMeta(player)}</td>
                      )}
                      {/* Formation fit: colored badge for XI (green/amber/red),
                          neutral badge showing best-role for non-XI. */}
                      {shows("fit") && (
                        <td className="py-2.5 px-4">
                          <div className="flex items-center gap-1.5">
                            {inXI ? (
                              <Badge
                                variant={
                                  tacticalFit === "natural"
                                    ? "success"
                                    : tacticalFit === "adapted"
                                      ? "accent"
                                      : "danger"
                                }
                                size="sm"
                              >
                                {translatePositionAbbreviation(t, currentPos)}
                              </Badge>
                            ) : (
                              <Badge variant="neutral" size="sm">
                                {translatePositionAbbreviation(
                                  t,
                                  getBestRoleForFormation(player, formation),
                                )}
                              </Badge>
                            )}
                            {wrongPos ? (
                              <span
                                className="text-amber-500"
                                title={t("squad.outOfPositionTooltip")}
                              >
                                <AlertTriangle className="w-3.5 h-3.5" />
                              </span>
                            ) : null}
                          </div>
                        </td>
                      )}
                      {/* Traits — all of them, wraps as needed */}
                      {shows("traits") && (
                        <td className="py-2.5 px-4">
                          <TraitList traits={player.traits || []} size="xs" />
                        </td>
                      )}
                      {shows("age") && (
                        <td className="py-2.5 px-4 text-sm text-gray-600 dark:text-gray-400 tabular-nums">
                          {age}
                        </td>
                      )}
                      {shows("condition") && (
                        <td className="py-2.5 px-4 w-28">
                          <ProgressBar
                            value={player.condition}
                            variant="auto"
                            size="sm"
                            showLabel
                          />
                        </td>
                      )}
                      {shows("morale") && (
                        <td className="py-2.5 px-4 text-sm text-gray-500 dark:text-gray-400 tabular-nums">
                          {player.morale}
                        </td>
                      )}
                      {/* OVR (moved next to identity block) */}
                      {shows("ovr") && (
                        <td className="py-2.5 px-4">
                          <span
                            className={`font-heading font-bold text-sm ${ratingTierClass(tierOf(ovr), "text")}`}
                          >
                            {ovr}
                          </span>
                        </td>
                      )}
                      {/* Contract: years + risk + expires_on + market pills */}
                      {shows("contract") && (
                        <td className="py-2.5 px-4 text-xs text-gray-600 dark:text-gray-400">
                          <div className="space-y-1">
                            <div className="flex items-center gap-1.5">
                              <span className="font-medium text-gray-700 dark:text-gray-300">
                                {getContractYearsRemaining(player.contract_end, clockDate)}
                              </span>
                              <Badge
                                variant={getContractRiskBadgeVariant(contractRiskLevel)}
                                size="sm"
                              >
                                {contractRiskLabel}
                              </Badge>
                            </div>
                            <div className="text-gray-500 dark:text-gray-400">
                              {player.contract_end
                                ? contractExpiryLabel(player.contract_end, i18n.language, t)
                                : "—"}
                            </div>
                            {player.transfer_listed || player.loan_listed || player.injury ? (
                              <div className="flex flex-wrap gap-1">
                                {player.transfer_listed ? (
                                  <Badge variant="accent" size="sm">
                                    {t("transfers.transfer")}
                                  </Badge>
                                ) : null}
                                {player.loan_listed ? (
                                  <Badge variant="primary" size="sm">
                                    {t("transfers.loan")}
                                  </Badge>
                                ) : null}
                                {player.injury ? <InjuryBadge injury={player.injury} /> : null}
                                {player.suspended_matches ? (
                                  <SuspensionBadge matches={player.suspended_matches} />
                                ) : null}
                              </div>
                            ) : null}
                          </div>
                        </td>
                      )}
                      {/* Actions (last column) */}
                      <td
                        className="py-2.5 px-4 text-right"
                        onClick={(e) => e.stopPropagation()}
                        onKeyDown={(e) => e.stopPropagation()}
                      >
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            const rect = e.currentTarget.getBoundingClientRect();
                            menuRefs.current.get(player.id)?.open(rect.left, rect.bottom + 4);
                          }}
                          aria-label={t("common.playerActions", { name: player.match_name })}
                          aria-haspopup="menu"
                          aria-expanded={openMenuPlayerId === player.id}
                          className="relative rounded-md p-1.5 text-gray-400 hover:text-gray-700 dark:hover:text-gray-200 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-400 transition-colors"
                        >
                          <MoreVertical className="h-4 w-4" />
                          {hasUrgentItems && (
                            <span className="absolute -right-0.5 -top-0.5 h-2 w-2 rounded-full bg-amber-400" />
                          )}
                        </button>
                      </td>
                    </tr>
                  </ContextMenu>
                );
              })}
            </tbody>
          </table>
          {filteredRoster.length === 0 ? (
            <div className="p-8 text-center text-gray-500 dark:text-gray-400 font-heading uppercase tracking-wider text-sm">
              {t("squad.noPlayers")}
            </div>
          ) : null}
        </div>
      </Card>

      {contractActionError ? (
        <div className="rounded-lg border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700 dark:border-red-900/50 dark:bg-red-950/30 dark:text-red-300">
          {contractActionError}
        </div>
      ) : null}
    </div>
  );
}
