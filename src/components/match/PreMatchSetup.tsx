import { usePlayerRatings } from "../../hooks/usePlayerRatings";
import { useRatingTiers } from "../../hooks/useRatingTiers";
import { ratingFigure } from "../../lib/ratingView";
import { SpokenRatingFigure, useSpokenRating } from "../players/ReadableRating";
import { resolveBackendKeyError } from "../../utils/backendI18n";
import { ratingTierClass } from "../../lib/ratingTier";
import { useMemo, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import type { FixtureData, GameStateData } from "../../store/gameStore";
import { getFixtureCompetitionName, getFixtureDisplayLabel } from "../../lib/helpers";
import { type MatchSnapshot, type EnginePlayerData, FORMATIONS, PLAY_STYLES } from "./types";
import OpponentReportButton from "../analysis/OpponentReportButton";
import PreMatchLineup, {
  parseFormationNeeds,
  POSITION_KEY_STATS,
  getStatVal,
} from "./PreMatchLineup";
import { condColor } from "../../lib/playerConditionDisplay";
import { getSetPieceStats } from "./SetPieceSelector";
import { FormationPitch } from "./FormationPitch";
import { makeTeamFallback } from "./helpers";
import {
  isPlayerExactForSlot,
  isPlayerOutOfPosition,
  normalisePosition,
  translatePositionAbbreviation,
} from "../squad/SquadTab.helpers";
import { PhaseBlueprintPanel } from "../tactics/PhaseBlueprintPanel";
import { setPlayerRole, setTacticsPhase } from "../../services/squadService";
import { getRoleOptions } from "../../lib/playerRoles";
import { buildPitchRows } from "../squad/SquadTab.helpers";
import type { PlayerRole, TacticsPhaseSettings } from "../../store/types";
import { PitchToken, Select, TeamLogo, ThemeToggle, type PitchFitTone } from "../ui";
import { ChevronRight, Crown, Footprints, CornerDownRight, CircleDot, Wand2 } from "lucide-react";
import { naturalPositionOf } from "../../lib/positions";

interface PreMatchSetupProps {
  snapshot: MatchSnapshot;
  gameState: GameStateData;
  currentFixture?: FixtureData | null;
  userSide: "Home" | "Away";
  onStart: () => void;
  onUpdateSnapshot: (snap: MatchSnapshot) => void;
  /** Rendered between the header and the tabs: the other ways to play this match. */
  viewModeSlot?: ReactNode;
  /** Rendered after it: what the manager can say before the match. */
  interactionsSlot?: ReactNode;
}

/**
 * A token is as wide as the pitch lets a row be: four across take a fifth of the width each, five a sixth,
 * so a token never passes 16 % of it (a container-query unit of the pitch) and never 6rem. The
 * fixed 96 px card this replaced overlapped its neighbours on a 360 px pitch. The role control is not
 * in the token: it lives in the selected-player panel, where it has room.
 */
const TOKEN_WIDTH = "w-[min(6rem,16cqw)]";

export default function PreMatchSetup({
  snapshot,
  gameState,
  currentFixture,
  userSide,
  onStart,
  onUpdateSnapshot,
  viewModeSlot,
  interactionsSlot,
}: PreMatchSetupProps) {
  const tierOf = useRatingTiers();
  const { t } = useTranslation();
  const [selectedStarterId, setSelectedStarterId] = useState<string | null>(null);
  // The pitch can take the whole width: the side panels step aside.
  const [pitchFocus, setPitchFocus] = useState(false);
  const [isAutoSelecting, setIsAutoSelecting] = useState(false);
  // Why the last line-up change did not go through: the screen shows what the club holds, so a
  // refused change must be said out loud rather than leave the manager guessing.
  const [lineupError, setLineupError] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<"team" | "opponent">("team");
  const [phase, setPhase] = useState<TacticsPhaseSettings | undefined>(() => {
    const uid = userSide === "Home" ? snapshot.home_team.id : snapshot.away_team.id;
    return gameState.teams.find((tm) => tm.id === uid)?.tactics_phase;
  });

  const handlePhaseChange = (patch: Partial<TacticsPhaseSettings>) => {
    setPhase((prev) => (prev ? { ...prev, ...patch } : ({ ...patch } as TacticsPhaseSettings)));
    void setTacticsPhase(patch).catch((err: unknown) => {
      console.error("Failed to set tactics phase:", err);
    });
  };

  // Player roles, editable from the pitch like on the tactics board; optimistic
  // local state persisted fire-and-forget, same pattern as the phase blueprint.
  const [playerRoles, setPlayerRoles] = useState<Record<string, PlayerRole>>(() => {
    const uid = userSide === "Home" ? snapshot.home_team.id : snapshot.away_team.id;
    return gameState.teams.find((tm) => tm.id === uid)?.player_roles ?? {};
  });

  const handlePlayerRoleChange = (playerId: string, role: PlayerRole) => {
    const previous = playerRoles[playerId] ?? "Standard";
    setPlayerRoles((prev) => ({ ...prev, [playerId]: role }));
    void setPlayerRole(playerId, role).catch((err: unknown) => {
      console.error("Failed to set player role:", err);
      // Roll back the optimistic value so the UI doesn't show a role that was
      // never persisted — unless the user has already picked something newer.
      setPlayerRoles((prev) =>
        prev[playerId] === role ? { ...prev, [playerId]: previous } : prev,
      );
    });
  };

  const homeTeam = snapshot.home_team;
  const awayTeam = snapshot.away_team;
  const userTeam = userSide === "Home" ? homeTeam : awayTeam;
  const oppTeam = userSide === "Home" ? awayTeam : homeTeam;
  // The opposition's ratings as the manager may read them: exact in his division, a scout's range
  // or nothing otherwise. The snapshot carries the engine's true values, which a screen never shows.
  const spokenRating = useSpokenRating();
  const oppRatings = usePlayerRatings(
    oppTeam.players.map((player) => player.id),
    oppTeam,
  );
  const userSetPieces = userSide === "Home" ? snapshot.home_set_pieces : snapshot.away_set_pieces;

  const homeFullTeam = gameState.teams.find((t) => t.id === homeTeam.id);
  const awayFullTeam = gameState.teams.find((t) => t.id === awayTeam.id);
  const homeTeamColor = homeFullTeam?.colors?.primary ?? "#10b981";
  const awayTeamColor = awayFullTeam?.colors?.primary ?? "#6366f1";
  const userColor = userSide === "Home" ? homeTeamColor : awayTeamColor;

  // Index the full squad so pitch tokens can be enriched with face/jersey/natural
  // position that the lightweight match snapshot player doesn't carry.
  const storeById = useMemo(
    () => new Map(gameState.players.map((p) => [p.id, p])),
    [gameState.players],
  );

  const jerseyNumberById = useMemo(
    () => new Map(gameState.players.map((p) => [p.id, p.jersey_number])),
    [gameState.players],
  );

  // Rich token for the user's command pitch (avatar, kit, OVR, fit ring).
  const renderUserToken = (
    player: EnginePlayerData,
    isSelected: boolean,
    slotPosition?: string,
    descriptionId?: string,
    focused = false,
  ) => {
    const sp = storeById.get(player.id);
    // With a granular slot (slot-aligned pitch), grade fit exactly like the
    // tactics board; otherwise fall back to the coarse group comparison.
    const fit: PitchFitTone = !sp
      ? "exact"
      : slotPosition
        ? isPlayerExactForSlot(sp, slotPosition)
          ? "exact"
          : isPlayerOutOfPosition(sp, slotPosition)
            ? "out"
            : "adapted"
        : normalisePosition(naturalPositionOf(sp)) === player.position
          ? "exact"
          : "out";
    const displayPosition = slotPosition ?? player.position;
    return (
      <div
        className={`flex ${TOKEN_WIDTH} flex-col items-center gap-0.5 rounded-xl px-0.5 py-1 ${
          isSelected ? "bg-accent-500/25 ring-2 ring-accent-300/70" : ""
        }`}
      >
        <PitchToken
          descriptionId={descriptionId}
          focused={focused}
          name={(sp?.match_name || player.name).toUpperCase()}
          positionAbbr={translatePositionAbbreviation(t, displayPosition)}
          position={displayPosition}
          ovr={player.ovr}
          condition={player.condition}
          fitTone={fit}
          avatar={
            sp
              ? { full_name: sp.full_name, match_name: sp.match_name, media: sp.media }
              : { full_name: player.name, match_name: player.name }
          }
          jerseyNumber={sp?.jersey_number}
        />
      </div>
    );
  };

  // Basic token for the opponent's scouting pitch: avatar, kit, and OVR only —
  // no fit ring or role furniture, which is the user's-side detail.
  const renderOppToken = (player: EnginePlayerData, slotPosition?: string) => {
    const sp = storeById.get(player.id);
    const displayPosition = slotPosition ?? player.position;
    return (
      <div className={`flex ${TOKEN_WIDTH} flex-col items-center gap-0.5 rounded-xl px-0.5 py-1`}>
        <PitchToken
          name={(sp?.match_name || player.name).toUpperCase()}
          positionAbbr={translatePositionAbbreviation(t, displayPosition)}
          position={displayPosition}
          ovr={ratingFigure(oppRatings[player.id])}
          ovrDescription={spokenRating(oppRatings[player.id] ?? null)}
          condition={player.condition}
          avatar={
            sp
              ? { full_name: sp.full_name, match_name: sp.match_name, media: sp.media }
              : { full_name: player.name, match_name: player.name }
          }
          jerseyNumber={sp?.jersey_number}
        />
      </div>
    );
  };

  const fixtureLabel = currentFixture
    ? getFixtureDisplayLabel(
        t,
        currentFixture,
        getFixtureCompetitionName(gameState, currentFixture, t),
      )
    : t("match.matchDay");

  const allSquadPlayers = gameState.players.filter((p) => p.team_id === userTeam.id);
  const userBench = userSide === "Home" ? (snapshot.home_bench ?? []) : (snapshot.away_bench ?? []);

  const formationNeeds = parseFormationNeeds(userTeam.formation);

  const reportLineupFailure = (err: unknown) => {
    setLineupError(resolveBackendKeyError(err, t("match.lineupChangeFailed")));
  };

  const handleFormationChange = async (formation: string) => {
    setLineupError(null);
    try {
      const snap = await invoke<MatchSnapshot>("apply_match_command", {
        command: { ChangeFormation: { side: userSide, formation } },
      });
      onUpdateSnapshot(snap);
    } catch (err) {
      console.error("Formation change failed:", err);
      reportLineupFailure(err);
    }
  };

  const handlePlayStyleChange = async (playStyle: string) => {
    setLineupError(null);
    try {
      const snap = await invoke<MatchSnapshot>("apply_match_command", {
        command: { ChangePlayStyle: { side: userSide, play_style: playStyle } },
      });
      onUpdateSnapshot(snap);
    } catch (err) {
      console.error("Play style change failed:", err);
      reportLineupFailure(err);
    }
  };

  const handleSwap = async (benchPlayerId: string) => {
    if (!selectedStarterId) return;
    setLineupError(null);
    try {
      const snap = await invoke<MatchSnapshot>("apply_match_command", {
        command: {
          PreMatchSwap: {
            side: userSide,
            player_off_id: selectedStarterId,
            player_on_id: benchPlayerId,
          },
        },
      });
      onUpdateSnapshot(snap);
    } catch (err) {
      console.error("Pre-match swap failed:", err);
      reportLineupFailure(err);
    }
    setSelectedStarterId(null);
  };

  const applySetPieceTaker = async (role: string, playerId: string) => {
    const commandMap: Record<string, string> = {
      penalty: "SetPenaltyTaker",
      freekick: "SetFreeKickTaker",
      corner: "SetCornerTaker",
      captain: "SetCaptain",
    };
    const cmdKey = commandMap[role];
    if (!cmdKey) return;
    try {
      const snap = await invoke<MatchSnapshot>("apply_match_command", {
        command: { [cmdKey]: { side: userSide, player_id: playerId } },
      });
      onUpdateSnapshot(snap);
    } catch (err) {
      console.error("Set piece taker change failed:", err);
      reportLineupFailure(err);
    }
  };

  const handleSetPieceTaker = async (role: string, playerId: string) => {
    setLineupError(null);
    await applySetPieceTaker(role, playerId);
  };

  const handleAutoSelect = async () => {
    setIsAutoSelecting(true);
    setLineupError(null);
    // Swaps are applied one at a time: if one is refused the earlier ones already stand in the
    // backend, so the screen must still be refreshed with the last line-up it returned.
    let snap: MatchSnapshot | null = null;
    try {
      const pool = [...userTeam.players, ...userBench];
      const idealIds = new Set<string>();

      for (const pos of ["Goalkeeper", "Defender", "Midfielder", "Forward"]) {
        const candidates = pool
          .filter((p) => p.position === pos)
          .sort((a, b) => b.ovr * (b.condition / 100) - a.ovr * (a.condition / 100));
        const needed = formationNeeds[pos] ?? 0;
        for (let i = 0; i < Math.min(needed, candidates.length); i++) {
          idealIds.add(candidates[i].id);
        }
      }

      if (idealIds.size < 11) {
        const rest = pool
          .filter((p) => !idealIds.has(p.id))
          .sort((a, b) => b.ovr * (b.condition / 100) - a.ovr * (a.condition / 100));
        for (const p of rest) {
          if (idealIds.size >= 11) break;
          idealIds.add(p.id);
        }
      }

      const currentIds = new Set(userTeam.players.map((p) => p.id));
      const toAdd = [...idealIds].filter((id) => !currentIds.has(id));
      const toRemove = [...currentIds].filter((id) => !idealIds.has(id));

      for (let i = 0; i < Math.min(toAdd.length, toRemove.length); i++) {
        snap = await invoke<MatchSnapshot>("apply_match_command", {
          command: {
            PreMatchSwap: {
              side: userSide,
              player_off_id: toRemove[i],
              player_on_id: toAdd[i],
            },
          },
        });
      }
    } catch (err) {
      console.error("Auto-select failed:", err);
      reportLineupFailure(err);
    } finally {
      if (snap) onUpdateSnapshot(snap);
      setIsAutoSelecting(false);
      setSelectedStarterId(null);
    }
  };

  const handleAutoSelectSetPieces = async () => {
    setLineupError(null);
    try {
      const ids = userTeam.players.map((p) => p.id);
      const result = await invoke<{
        captain: string | null;
        penalty_taker: string | null;
        free_kick_taker: string | null;
        corner_taker: string | null;
      }>("auto_select_set_pieces", { playerIds: ids });
      if (result.captain) await applySetPieceTaker("captain", result.captain);
      if (result.penalty_taker) await applySetPieceTaker("penalty", result.penalty_taker);
      if (result.free_kick_taker) await applySetPieceTaker("freekick", result.free_kick_taker);
      if (result.corner_taker) await applySetPieceTaker("corner", result.corner_taker);
    } catch (err) {
      console.error("Auto-select set pieces failed:", err);
      reportLineupFailure(err);
    }
  };

  const sortedForRole = (role: string) => {
    const allowGk = role === "captain";
    return userTeam.players
      .filter((p) => allowGk || p.position !== "Goalkeeper")
      .map((p) => {
        const fullData = allSquadPlayers.find((sp) => sp.id === p.id);
        const score = fullData ? getSetPieceStats(role, fullData).score : 0;
        return { id: p.id, name: p.name, score };
      })
      .sort((a, b) => b.score - a.score);
  };

  const positions = ["Goalkeeper", "Defender", "Midfielder", "Forward"];
  const oppPositions = positions.filter((pos) => oppTeam.players.some((p) => p.position === pos));

  // The slot a starter fills is his place in the XI: entry i of the XI plays formation slot i.
  const slotPositions = buildPitchRows(userTeam.formation).flatMap((row) => row.positions);
  const selectedStarter = userTeam.players.find((p) => p.id === selectedStarterId) ?? null;
  const selectedSlotPosition = selectedStarter
    ? slotPositions[userTeam.players.indexOf(selectedStarter)]
    : undefined;

  /** The selected starter's own controls: his role, where the pitch has no room for a select. */
  const renderSelectedPlayerPanel = () => {
    const deployed = selectedStarter ? (selectedSlotPosition ?? selectedStarter.position) : null;
    return (
      <section
        aria-labelledby="selected-player-title"
        className="rounded-xl border border-line bg-panel p-4 shadow-sm"
      >
        <h3
          id="selected-player-title"
          className="mb-2 text-caption font-heading font-bold uppercase tracking-label text-fg-muted"
        >
          {t("match.selectedPlayer.title")}
        </h3>
        {selectedStarter && deployed ? (
          <>
            <p className="text-body font-semibold text-fg">{selectedStarter.name}</p>
            <p className="mb-2 text-caption text-fg-muted">
              {translatePositionAbbreviation(t, deployed)} · {Math.round(selectedStarter.condition)}
              %
            </p>
            <label
              htmlFor="selected-player-role"
              className="mb-1 block text-caption font-heading uppercase tracking-label text-fg-muted"
            >
              {t("match.selectedPlayer.role")}
            </label>
            <Select
              id="selected-player-role"
              selectSize="sm"
              fullWidth
              value={playerRoles[selectedStarter.id] ?? "Standard"}
              onChange={(e) =>
                handlePlayerRoleChange(selectedStarter.id, e.target.value as PlayerRole)
              }
            >
              {getRoleOptions(deployed, playerRoles[selectedStarter.id] ?? "Standard").map(
                (role) => (
                  <option key={role} value={role}>
                    {t(`tactics.playerRoles.${role}`, role)}
                  </option>
                ),
              )}
            </Select>
          </>
        ) : (
          <p className="text-caption text-fg-muted">{t("match.selectedPlayer.hint")}</p>
        )}
      </section>
    );
  };

  const renderSetPieces = () => (
    <div className="rounded-xl border border-gray-200 dark:border-navy-700 bg-white dark:bg-navy-800 p-4 shadow-sm transition-colors duration-300">
      <div className="flex items-center justify-between mb-2.5">
        <p className="text-[10px] font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400">
          {t("match.setPiecesCaptain")}
        </p>
        <button
          type="button"
          onClick={handleAutoSelectSetPieces}
          className="flex items-center gap-1.5 rounded-lg border border-accent-200 dark:border-accent-500/20 bg-accent-50 hover:bg-accent-100 dark:bg-accent-500/10 dark:hover:bg-accent-500/20 px-3 py-1.5 font-heading font-bold text-[10px] uppercase tracking-wider text-accent-700 dark:text-accent-400 transition-colors"
        >
          <Wand2 className="h-3 w-3" />
          {t("match.autoSelectTakers")}
        </button>
      </div>
      <div className="grid grid-cols-2 gap-3">
        {setPieceItems.map(({ role, label, Icon, current }) => (
          <div key={role}>
            <label
              htmlFor={`set-piece-taker-${role}`}
              className="mb-1.5 flex items-center gap-1 text-[10px] font-heading uppercase tracking-widest text-gray-500 dark:text-gray-400"
            >
              <Icon className="h-3 w-3" />
              {label}
            </label>
            <Select
              id={`set-piece-taker-${role}`}
              value={current ?? ""}
              onChange={(e) => handleSetPieceTaker(role, e.target.value)}
              selectSize="xs"
              fullWidth
            >
              <option value="">—</option>
              {sortedForRole(role).map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </Select>
          </div>
        ))}
      </div>
    </div>
  );

  // YOUR TEAM tab: fixed 3-panel (subs+fit / pitch / set-pieces). The page never
  // scrolls — each panel scrolls internally.
  const renderTeamView = () => (
    <div
      className={`grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden p-4 ${
        pitchFocus ? "" : "xl:grid-cols-[300px_1fr_320px]"
      }`}
    >
      {/* Left: formation fit + auto-select + substitutes */}
      <div className={`min-h-0 overflow-y-auto ${pitchFocus ? "hidden" : ""}`}>
        <PreMatchLineup
          userTeam={userTeam}
          userBench={userBench}
          userColor={userColor}
          formationNeeds={formationNeeds}
          selectedStarterId={selectedStarterId}
          isAutoSelecting={isAutoSelecting}
          onSelectStarter={setSelectedStarterId}
          onSwap={handleSwap}
          onAutoSelect={handleAutoSelect}
          jerseyNumberById={jerseyNumberById}
          formationControls={
            <div className="flex gap-2">
              <Select
                value={FORMATIONS.includes(userTeam.formation) ? userTeam.formation : FORMATIONS[0]}
                onChange={(e) => handleFormationChange(e.target.value)}
                selectSize="sm"
                fullWidth
                aria-label={t("tactics.formation")}
              >
                {FORMATIONS.map((f) => (
                  <option key={f} value={f}>
                    {f}
                  </option>
                ))}
              </Select>
              <Select
                value={userTeam.play_style}
                onChange={(e) => handlePlayStyleChange(e.target.value)}
                selectSize="sm"
                fullWidth
                aria-label={t("tactics.playStyle")}
              >
                {PLAY_STYLES.map((style) => (
                  <option key={style} value={style}>
                    {t(`common.playStyles.${style}`, style)}
                  </option>
                ))}
              </Select>
            </div>
          }
          showStartingList={false}
        />
      </div>
      {/* Center: the pitch — portrait aspect (SVG is 100x140) so it fills the
          column height without squishing, capped by available width. */}
      <div className="relative flex min-h-0 items-center justify-center overflow-hidden">
        <button
          type="button"
          aria-pressed={pitchFocus}
          aria-label={t("match.pitchFocus.expand")}
          onClick={() => setPitchFocus((current) => !current)}
          className="absolute right-1 top-1 z-30 rounded-lg border border-line bg-panel/90 px-2.5 py-1 font-heading text-caption font-bold uppercase tracking-label text-fg shadow-sm hover:bg-panel focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-panel"
        >
          {pitchFocus ? t("match.pitchFocus.collapse") : t("match.pitchFocus.expand")}
        </button>
        <FormationPitch
          formation={userTeam.formation}
          players={userTeam.players}
          selectedId={selectedStarterId}
          onPlayerClick={(id) => setSelectedStarterId(id === selectedStarterId ? null : id)}
          renderToken={(p, { isSelected, slotPosition, descriptionId, focused }) =>
            renderUserToken(p, isSelected, slotPosition, descriptionId, focused)
          }
          className="@container aspect-[5/7] h-full max-h-full w-auto max-w-full"
        />
        {/* With the side panels away, the selected player's role control stays reachable here. */}
        {pitchFocus ? (
          <div className="absolute bottom-1 left-1 z-30 w-64">{renderSelectedPlayerPanel()}</div>
        ) : null}
      </div>
      {/* Right: the selected player, set pieces + phase blueprint */}
      <div className={`flex min-h-0 flex-col gap-4 overflow-y-auto ${pitchFocus ? "hidden" : ""}`}>
        {pitchFocus ? null : renderSelectedPlayerPanel()}
        {renderSetPieces()}
        <div className="rounded-xl border border-gray-200 dark:border-navy-700 bg-white dark:bg-navy-800 shadow-sm transition-colors duration-300">
          <div className="border-b border-gray-100 dark:border-navy-700 px-3 py-2.5">
            <p className="text-[10px] font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400">
              {t("tactics.phaseBlueprint")}
            </p>
          </div>
          <PhaseBlueprintPanel tacticsPhase={phase} onTacticsPhaseChange={handlePhaseChange} />
        </div>
      </div>
    </div>
  );

  // OPPONENT tab: full-width scouting (their shape + squad scouting list).
  const renderOpponentView = () => (
    <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden p-4 lg:grid-cols-2">
      {/* Left: opponent shape */}
      <div className="flex min-h-0 flex-col gap-2 overflow-hidden">
        {/* Beside the report's button, so the button takes no height from the pitch. */}
        <div className="flex items-start justify-between gap-2">
          <div>
            <p className="text-[10px] font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400">
              {oppTeam.name}
            </p>
            <p className="text-[10px] text-gray-500 dark:text-gray-400 font-heading mt-0.5">
              {oppTeam.formation} ·{" "}
              {t(`common.playStyles.${oppTeam.play_style}`, oppTeam.play_style)}
            </p>
          </div>
          <OpponentReportButton gameState={gameState} teamId={oppTeam.id} />
        </div>
        <div className="flex min-h-0 flex-1 items-center justify-center overflow-hidden">
          <FormationPitch
            formation={oppTeam.formation}
            players={oppTeam.players}
            renderToken={(p, { slotPosition }) => renderOppToken(p, slotPosition)}
            className="@container aspect-[5/7] h-full max-h-full w-auto max-w-full"
          />
        </div>
      </div>
      {/* Right: scouting list (scrolls internally) */}
      <div className="min-h-0 overflow-y-auto pr-1">
        {oppPositions.map((pos) => {
          const players = oppTeam.players.filter((p) => p.position === pos);
          if (!players.length) return null;
          const keyStats = POSITION_KEY_STATS[pos] ?? [];
          return (
            <div key={pos} className="mb-3">
              <div className="flex items-center justify-between mb-1 px-2">
                <p className="text-[10px] font-heading uppercase tracking-widest text-gray-500 dark:text-gray-400">
                  {t(`common.positionGroups.${pos}`)}
                </p>
                <div className="flex items-center">
                  <span className="text-[8px] font-heading uppercase tracking-widest text-gray-400 dark:text-gray-600 w-7 text-center">
                    OVR
                  </span>
                  {keyStats.map((s) => (
                    <span
                      key={s.label}
                      className="text-[8px] font-heading uppercase tracking-widest text-gray-400 dark:text-gray-600 w-7 text-center"
                    >
                      {s.label}
                    </span>
                  ))}
                  <span className="text-[8px] font-heading uppercase tracking-widest text-gray-400 dark:text-gray-600 w-8 text-right">
                    COND
                  </span>
                </div>
              </div>
              {players.map((p) => (
                <div
                  key={p.id}
                  className="flex items-center gap-2 py-1.5 px-2 rounded hover:bg-gray-100 dark:hover:bg-navy-700/30 transition-colors"
                >
                  <div
                    aria-hidden="true"
                    className="h-7 w-7 shrink-0 rounded-full bg-gray-200 dark:bg-navy-600 flex items-center justify-center text-[10px] font-heading font-bold text-gray-500 dark:text-gray-400 transition-colors duration-300"
                  >
                    {ratingFigure(oppRatings[p.id])}
                  </div>
                  <span className="flex-1 truncate text-sm text-gray-700 dark:text-gray-300">
                    {p.name}
                  </span>
                  <div className="flex items-center">
                    <SpokenRatingFigure
                      rating={oppRatings[p.id] ?? null}
                      className={`text-[10px] font-heading font-bold tabular-nums w-7 text-center ${ratingTierClass(oppRatings[p.id]?.kind === "exact" ? tierOf(p.ovr) : "Rest", "text")}`}
                    />
                    {keyStats.map((s) => (
                      <span
                        key={s.label}
                        className={`text-[10px] font-heading tabular-nums w-7 text-center ${ratingTierClass(oppRatings[p.id]?.kind === "exact" ? tierOf(getStatVal(p, s.key)) : "Rest", "text")}`}
                      >
                        {oppRatings[p.id]?.kind === "exact" ? (
                          getStatVal(p, s.key)
                        ) : (
                          <>
                            <span aria-hidden="true">—</span>
                            <span className="sr-only">{t("playerRating.notKnown")}</span>
                          </>
                        )}
                      </span>
                    ))}
                  </div>
                  <span className={`text-xs tabular-nums w-8 text-right ${condColor(p.condition)}`}>
                    {Math.round(p.condition)}%
                  </span>
                </div>
              ))}
            </div>
          );
        })}
      </div>
    </div>
  );

  const setPieceItems = [
    {
      role: "captain",
      label: t("match.captain"),
      Icon: Crown,
      current: userSetPieces.captain,
    },
    {
      role: "penalty",
      label: t("match.penaltyTaker"),
      Icon: CircleDot,
      current: userSetPieces.penalty_taker,
    },
    {
      role: "freekick",
      label: t("match.freeKickTaker"),
      Icon: Footprints,
      current: userSetPieces.free_kick_taker,
    },
    {
      role: "corner",
      label: t("match.cornerTaker"),
      Icon: CornerDownRight,
      current: userSetPieces.corner_taker,
    },
  ];

  return (
    <div className="flex h-screen flex-col bg-gray-100 dark:bg-navy-900 text-gray-900 dark:text-white transition-colors duration-300">
      {/* Header */}
      <header className="shrink-0 border-b border-gray-200 dark:border-navy-700 bg-white dark:bg-navy-800 transition-colors duration-300">
        <div className="flex items-center gap-6 px-6 pt-5 pb-4">
          {/* Home team */}
          <div className="flex flex-1 items-center gap-4 min-w-0">
            <TeamLogo
              team={homeFullTeam ?? makeTeamFallback(homeTeam.name)}
              className="h-14 w-14 shrink-0 rounded-xl flex items-center justify-center font-heading font-bold text-lg overflow-hidden"
              imageClassName="h-11 w-11 object-contain drop-shadow"
              style={{
                backgroundColor: `${homeTeamColor}30`,
                borderColor: homeTeamColor,
                borderWidth: 2,
              }}
            />
            <div className="min-w-0">
              <p className="font-heading font-bold text-lg text-gray-900 dark:text-white truncate">
                {homeTeam.name}
              </p>
              <p className="text-xs text-gray-500 dark:text-gray-400 mt-0.5">
                {homeTeam.formation} ·{" "}
                {t(`common.playStyles.${homeTeam.play_style}`, homeTeam.play_style)}
              </p>
            </div>
          </div>

          {/* Center: fixture label + VS + Start */}
          <div className="shrink-0 flex flex-col items-center gap-3">
            <div className="text-center">
              <p className="text-[10px] font-heading uppercase tracking-widest text-accent-600 dark:text-accent-400">
                {fixtureLabel}
              </p>
              <p className="text-2xl font-heading font-bold text-gray-400 dark:text-gray-600">VS</p>
            </div>
            <button
              type="button"
              onClick={onStart}
              className="flex items-center gap-2 rounded-xl bg-gradient-to-r from-primary-500 to-primary-600 px-8 py-3 font-heading font-bold uppercase tracking-wider text-sm text-white shadow-lg shadow-primary-500/20 transition-all hover:from-primary-600 hover:to-primary-700 hover:scale-[1.02] active:scale-[0.98]"
            >
              {t("match.startMatch")}
              <ChevronRight className="h-4 w-4" />
            </button>
          </div>

          {/* Away team */}
          <div className="flex flex-1 items-center gap-4 flex-row-reverse min-w-0">
            <TeamLogo
              team={awayFullTeam ?? makeTeamFallback(awayTeam.name)}
              className="h-14 w-14 shrink-0 rounded-xl flex items-center justify-center font-heading font-bold text-lg overflow-hidden"
              imageClassName="h-11 w-11 object-contain drop-shadow"
              style={{
                backgroundColor: `${awayTeamColor}30`,
                borderColor: awayTeamColor,
                borderWidth: 2,
              }}
            />
            <div className="min-w-0 text-right">
              <p className="font-heading font-bold text-lg text-gray-900 dark:text-white truncate">
                {awayTeam.name}
              </p>
              <p className="text-xs text-gray-500 dark:text-gray-400 mt-0.5">
                {awayTeam.formation} ·{" "}
                {t(`common.playStyles.${awayTeam.play_style}`, awayTeam.play_style)}
              </p>
            </div>
          </div>

          <div className="shrink-0">
            <ThemeToggle />
          </div>
        </div>
      </header>
      {lineupError ? (
        <p
          role="alert"
          className="shrink-0 border-b border-line bg-warning-tint px-6 py-2 text-body text-warning"
        >
          {lineupError}
        </p>
      ) : null}

      {viewModeSlot}
      {interactionsSlot}

      {/* Your Team / Opponent tabs */}
      <div className="shrink-0 flex items-center gap-1 border-b border-gray-200 dark:border-navy-700 bg-gray-50/80 dark:bg-navy-800/50 px-4">
        {[
          { id: "team" as const, label: userTeam.name },
          { id: "opponent" as const, label: `${t("match.opponent")} · ${oppTeam.name}` },
        ].map((tab) => (
          <button
            key={tab.id}
            type="button"
            onClick={() => setActiveTab(tab.id)}
            className={`-mb-px border-b-2 px-4 py-2.5 text-[11px] font-heading font-bold uppercase tracking-widest transition-colors ${
              activeTab === tab.id
                ? "border-primary-500 text-primary-600 dark:text-primary-400"
                : "border-transparent text-gray-500 hover:text-gray-700 dark:text-gray-400 dark:hover:text-gray-200"
            }`}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {activeTab === "team" ? renderTeamView() : renderOpponentView()}
    </div>
  );
}
