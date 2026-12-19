import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { GameStateData } from "../../store/gameStore";
import type { MatchSnapshot, MatchEvent } from "./types";
import MatchEventSideBadge from "./MatchEventSideBadge";
import { getEventDisplay, getPlayerName, goalPlayerLabel, makeTeamFallback } from "./helpers";
import InteractionLauncher from "../interactions/InteractionLauncher";
import { TeamLogo, ThemeToggle } from "../ui";
import { QuickStat, renderScorers, PlayerRatingsPanel } from "./PostMatchHelpers";
import { PossessionDonut } from "./PostMatchCharts";
import { resolveMatchStatistics } from "./postMatchStats";
import MatchAnalysisButton from "../analysis/MatchAnalysisButton";
import { wentToExtraTime } from "./extraTime";
import { eventsFromStoredResult, PLAYED_OUT_PHASES } from "./finalResult";
import { tieVerdictOf } from "./tieVerdict";
import type { FixtureData } from "../../store/gameStore";
import {
  Trophy,
  TrendingDown,
  Minus,
  MessageCircle,
  ChevronRight,
  BarChart3,
  Users,
  FileText,
  Shield,
} from "lucide-react";

interface PostMatchScreenProps {
  snapshot: MatchSnapshot;
  gameState: GameStateData;
  userSide: "Home" | "Away" | null;
  isSpectator: boolean;
  importantEvents: MatchEvent[];
  /**
   * The result the career stored for this fixture: the authoritative record of the match's
   * statistics, key events and shootout once it is finalised. Absent while no career holds one.
   */
  storedResult?: NonNullable<FixtureData["result"]> | null;
  spatialResult?: {
    homeGoals: number;
    awayGoals: number;
    events: MatchEvent[];
  } | null;
  /** The match this report is about, which the talk and the press about it are held for. */
  fixtureRef?: { competitionId?: string | null; fixtureId: string } | null;
  /** Refreshes the game after the manager has spoken. */
  onGameUpdate?: (game: GameStateData) => void;
  onContinue: () => void;
  onFinish: () => void;
  /** Present only when a 2D replay of this match was stored; opens it read-only. */
  onWatchReplay?: () => void;
}

type PostMatchTab = "teamTalk" | "matchReport" | "playerRatings" | "tactics";

const SET_PIECE_CLEAR_EVENTS = new Set([
  "ShotOffTarget",
  "ShotBlocked",
  "ShotSaved",
  "PenaltyMiss",
  "Clearance",
  "Interception",
  "PassIntercepted",
  "GoalKick",
]);

export function computeGoalSources(
  events: MatchEvent[],
  side: "Home" | "Away",
): { openPlay: number; corners: number; freekicks: number; penalties: number } {
  const sources = { openPlay: 0, corners: 0, freekicks: 0, penalties: 0 };
  // Track (type, side) so a set piece by one team doesn't attribute the other's goal
  let lastSetPiece: { type: "Corner" | "FreeKick"; side: "Home" | "Away" } | null = null;
  for (const evt of events) {
    if (evt.event_type === "Corner") {
      lastSetPiece = { type: "Corner", side: evt.side };
    } else if (evt.event_type === "FreeKick") {
      lastSetPiece = null;
      // Only dangerous FKs: taking side must be in their attacking third
      const dangerousZone = evt.side === "Home" ? "AwayDefense" : "HomeDefense";
      if (evt.zone === dangerousZone) {
        lastSetPiece = { type: "FreeKick", side: evt.side };
      }
    } else if (SET_PIECE_CLEAR_EVENTS.has(evt.event_type)) {
      lastSetPiece = null;
    } else if (evt.event_type === "Goal") {
      if (evt.side === side) {
        if (lastSetPiece?.type === "Corner" && lastSetPiece.side === side) sources.corners++;
        else if (lastSetPiece?.type === "FreeKick" && lastSetPiece.side === side)
          sources.freekicks++;
        else sources.openPlay++;
      }
      lastSetPiece = null;
    } else if (evt.event_type === "PenaltyGoal") {
      if (evt.side === side) sources.penalties++;
      lastSetPiece = null;
    }
  }
  return sources;
}

export default function PostMatchScreen({
  snapshot,
  gameState,
  userSide,
  isSpectator,
  importantEvents,
  storedResult,
  spatialResult,
  fixtureRef,
  onGameUpdate,
  onContinue,
  onFinish,
  onWatchReplay,
}: PostMatchScreenProps) {
  const { t } = useTranslation();
  // Per instance, so two reports on one page (a reopened one beside a fresh one) never share ids.
  const reportId = useId();
  const scorersHeadingId = `${reportId}-scorers`;
  const substitutionsHeadingId = `${reportId}-substitutions`;
  const [activeTab, setActiveTab] = useState<PostMatchTab>(
    !isSpectator && userSide ? "teamTalk" : "matchReport",
  );

  const homeFullTeam = gameState.teams.find((t) => t.id === snapshot.home_team.id);
  const awayFullTeam = gameState.teams.find((t) => t.id === snapshot.away_team.id);
  const homeTeam = homeFullTeam ?? makeTeamFallback(snapshot.home_team.name);
  const awayTeam = awayFullTeam ?? makeTeamFallback(snapshot.away_team.name);
  const homeTeamColor = homeFullTeam?.colors?.primary || "#10b981";
  const awayTeamColor = awayFullTeam?.colors?.primary || "#6366f1";

  const homeScore = spatialResult?.homeGoals ?? snapshot.home_score;
  const awayScore = spatialResult?.awayGoals ?? snapshot.away_score;
  const reportEvents = spatialResult?.events ?? snapshot.events;
  const userScore = userSide === "Home" ? homeScore : awayScore;
  const oppScore = userSide === "Home" ? awayScore : homeScore;

  // The match score stays the regulation/ET score; a level tie decided on
  // penalties resolves the verdict via the shootout tally instead.
  // A managed or reopened match has no live shootout snapshot: the career's stored tally is it.
  const storedShootout =
    storedResult?.home_penalties != null && storedResult.away_penalties != null
      ? { home_scored: storedResult.home_penalties, away_scored: storedResult.away_penalties }
      : null;
  const shootout = snapshot.penalty_shootout ?? storedShootout;
  const userPens = userSide === "Home" ? shootout?.home_scored : shootout?.away_scored;
  const oppPens = userSide === "Home" ? shootout?.away_scored : shootout?.home_scored;
  // The report records whether extra time was played; a clock threshold would read long stoppage
  // time as extra time.
  const afterExtraTime = wentToExtraTime(storedResult?.report);

  // A tie's verdict is the career's own resolution of it (aggregate, extra time, penalties), never
  // this leg's score: the winner of the return leg can be the club that is out.
  const tieVerdict = fixtureRef
    ? tieVerdictOf(
        [...(gameState.competitions ?? []), gameState.league],
        fixtureRef,
        snapshot.home_team.id,
      )
    : null;
  const userTeamId = userSide === "Home" ? snapshot.home_team.id : snapshot.away_team.id;
  const winnerName = tieVerdict
    ? tieVerdict.winnerId === snapshot.home_team.id
      ? snapshot.home_team.name
      : snapshot.away_team.name
    : "";

  // In a two-legged tie the leg is judged on its own score: a shootout belongs to the tie, whose
  // verdict is shown below, and must not turn this leg into a win or a loss.
  const legSettledByShootout = tieVerdict ? !tieVerdict.singleLeg : false;
  const resultType =
    userScore > oppScore
      ? "win"
      : userScore < oppScore
        ? "loss"
        : !legSettledByShootout &&
            userPens !== undefined &&
            oppPens !== undefined &&
            userPens !== oppPens
          ? userPens > oppPens
            ? "win"
            : "loss"
          : "draw";

  // The key moments to list: what the screen collected live, else what the career recorded.
  const timeline =
    importantEvents.length > 0
      ? importantEvents
      : storedResult
        ? eventsFromStoredResult(storedResult)
        : reportEvents;
  const keyEvents = timeline.filter((e) =>
    [
      "Goal",
      "PenaltyGoal",
      "YellowCard",
      "RedCard",
      "SecondYellow",
      "PenaltyMiss",
      "Injury",
    ].includes(e.event_type),
  );

  // Only a classic match the engine played out holds every event; a stored result's goals or the
  // key moments above would under-count, so they are never counted.
  const liveTimelineIsComplete = !spatialResult && PLAYED_OUT_PHASES.has(snapshot.phase);
  const stats = resolveMatchStatistics({
    report: storedResult?.report,
    events: reportEvents,
    eventsAreComplete: liveTimelineIsComplete,
  });

  const tabs: { id: PostMatchTab; label: string; icon: React.ReactNode }[] = [
    ...(!isSpectator && userSide
      ? [
          {
            id: "teamTalk" as PostMatchTab,
            label: t("match.postMatchTeamTalk"),
            icon: <MessageCircle className="w-4 h-4" />,
          },
        ]
      : []),
    {
      id: "matchReport",
      label: t("match.matchReport"),
      icon: <FileText className="w-4 h-4" />,
    },
    {
      id: "playerRatings",
      label: t("match.playerRatings"),
      icon: <Users className="w-4 h-4" />,
    },
    {
      id: "tactics",
      label: t("match.tacticsTab"),
      icon: <Shield className="w-4 h-4" />,
    },
  ];

  return (
    <div className="min-h-screen bg-gray-100 text-gray-900 dark:bg-navy-900 dark:text-white flex flex-col transition-colors duration-300">
      {/* Result Header */}
      <header
        className={`border-b border-gray-200 dark:border-navy-700 px-4 py-6 transition-colors duration-300 ${
          resultType === "win"
            ? "bg-linear-to-r from-primary-100 via-white to-primary-100 dark:from-primary-900/50 dark:via-navy-900 dark:to-primary-900/50"
            : resultType === "loss"
              ? "bg-linear-to-r from-red-100 via-white to-red-100 dark:from-red-900/30 dark:via-navy-900 dark:to-red-900/30"
              : "bg-linear-to-r from-gray-200 via-white to-gray-200 dark:from-navy-800 dark:via-navy-900 dark:to-navy-800"
        }`}
      >
        <div className="text-center relative">
          <ThemeToggle className="absolute right-0 top-0" />

          {/* Result badge */}
          {!isSpectator && userSide && (
            <div className="mb-3">
              {resultType === "win" && (
                <div className="inline-flex items-center gap-2 px-4 py-1.5 bg-primary-100 dark:bg-primary-500/20 rounded-full transition-colors duration-300">
                  <Trophy className="w-4 h-4 text-accent-700 dark:text-accent-400" />
                  <span className="font-heading font-bold text-sm uppercase tracking-widest text-primary-700 dark:text-primary-400">
                    {t("match.victory")}
                  </span>
                </div>
              )}
              {resultType === "loss" && (
                <div className="inline-flex items-center gap-2 px-4 py-1.5 bg-red-500/20 rounded-full">
                  <TrendingDown className="w-4 h-4 text-red-400" />
                  <span className="font-heading font-bold text-sm uppercase tracking-widest text-red-400">
                    {t("match.defeat")}
                  </span>
                </div>
              )}
              {resultType === "draw" && (
                <div className="inline-flex items-center gap-2 px-4 py-1.5 bg-gray-500/20 rounded-full">
                  <Minus className="w-4 h-4 text-gray-400" />
                  <span className="font-heading font-bold text-sm uppercase tracking-widest text-gray-400">
                    {t("match.draw")}
                  </span>
                </div>
              )}
            </div>
          )}

          {/* Scoreboard */}
          <div className="flex items-center justify-center gap-10">
            <div className="flex items-center gap-4">
              <TeamLogo
                team={homeTeam}
                className="w-14 h-14 rounded-xl flex items-center justify-center font-heading font-bold text-lg overflow-hidden"
                imageClassName="h-10 w-10 object-contain drop-shadow"
                style={{
                  backgroundColor: `${homeTeamColor}30`,
                  borderColor: homeTeamColor,
                  borderWidth: 2,
                }}
              />
              <p className="font-heading font-bold text-base text-gray-800 dark:text-gray-200">
                {snapshot.home_team.name}
              </p>
            </div>

            <div className="flex items-center gap-5">
              <span className="text-5xl font-heading font-bold text-gray-900 dark:text-white tabular-nums">
                {homeScore}
              </span>
              <div className="text-center">
                <p className="text-xs font-heading uppercase tracking-widest text-accent-700 dark:text-accent-400">
                  {afterExtraTime ? t("match.afterExtraTime") : t("match.fullTime")}
                </p>
                {!afterExtraTime && (
                  <p className="text-base font-heading font-bold text-gray-500 dark:text-gray-500">
                    {t("match.ft")}
                  </p>
                )}
                {shootout && (
                  <p className="text-sm font-heading font-bold text-gray-500 dark:text-gray-400 tabular-nums whitespace-nowrap">
                    {t("match.pen")} {shootout.home_scored}–{shootout.away_scored}
                  </p>
                )}
              </div>
              <span className="text-5xl font-heading font-bold text-gray-900 dark:text-white tabular-nums">
                {awayScore}
              </span>
            </div>

            <div className="flex items-center gap-4">
              <p className="font-heading font-bold text-base text-gray-800 dark:text-gray-200">
                {snapshot.away_team.name}
              </p>
              <TeamLogo
                team={awayTeam}
                className="w-14 h-14 rounded-xl flex items-center justify-center font-heading font-bold text-lg overflow-hidden"
                imageClassName="h-10 w-10 object-contain drop-shadow"
                style={{
                  backgroundColor: `${awayTeamColor}30`,
                  borderColor: awayTeamColor,
                  borderWidth: 2,
                }}
              />
            </div>
          </div>

          {tieVerdict && (
            <section
              aria-label={t("match.tieVerdict.label")}
              className="mt-4 flex flex-col items-center gap-1 text-center"
            >
              <p className="font-heading font-bold text-base uppercase tracking-label text-fg">
                {tieVerdict.isFinal
                  ? t("match.tieVerdict.champions", { team: winnerName })
                  : !isSpectator && userSide
                    ? tieVerdict.winnerId === userTeamId
                      ? t("match.tieVerdict.qualified")
                      : t("match.tieVerdict.eliminated")
                    : t("match.tieVerdict.advances", { team: winnerName })}
              </p>
              {!tieVerdict.singleLeg && (
                <p className="text-body text-fg-muted tabular-nums">
                  {t("match.tieVerdict.aggregate", {
                    home: snapshot.home_team.name,
                    homeGoals: tieVerdict.homeAggregate,
                    awayGoals: tieVerdict.awayAggregate,
                    away: snapshot.away_team.name,
                  })}
                </p>
              )}
              {tieVerdict.penalties && (
                <p className="text-body text-fg-muted tabular-nums">
                  {t("match.tieVerdict.penalties", {
                    team: winnerName,
                    won: tieVerdict.penalties.won,
                    lost: tieVerdict.penalties.lost,
                  })}
                </p>
              )}
            </section>
          )}
        </div>
      </header>

      {/* Sticky Action Bar */}
      <div className="sticky top-0 z-10 bg-white dark:bg-navy-800 border-b border-gray-200 dark:border-navy-700 shadow-sm transition-colors duration-300">
        <div className="px-6 py-3 flex items-center justify-center gap-3">
          {onWatchReplay && (
            <button
              type="button"
              onClick={onWatchReplay}
              className="flex items-center gap-2 px-5 py-2 bg-gray-100 hover:bg-gray-200 dark:bg-navy-700 dark:hover:bg-navy-600 rounded-lg font-heading font-bold uppercase tracking-wider text-sm text-gray-700 dark:text-gray-300 transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-focus"
            >
              {t("match.reviewMatch")}
            </button>
          )}
          {isSpectator ? (
            <button
              type="button"
              onClick={onFinish}
              className="flex items-center gap-2 px-6 py-2 bg-linear-to-r from-primary-500 to-primary-600 hover:from-primary-600 hover:to-primary-700 rounded-lg font-heading font-bold uppercase tracking-wider text-sm text-white shadow-md shadow-primary-500/20 transition-all"
            >
              {t("match.continueDashboard")}
              <ChevronRight className="w-4 h-4" />
            </button>
          ) : (
            <>
              <button
                type="button"
                onClick={onFinish}
                className="flex items-center gap-2 px-5 py-2 bg-gray-100 hover:bg-gray-200 dark:bg-navy-700 dark:hover:bg-navy-600 rounded-lg font-heading font-bold uppercase tracking-wider text-sm text-gray-700 dark:text-gray-300 transition-colors"
              >
                {t("match.skip")}
              </button>
              <button
                type="button"
                onClick={onContinue}
                className="flex items-center gap-2 px-6 py-2 bg-linear-to-r from-primary-500 to-primary-600 hover:from-primary-600 hover:to-primary-700 rounded-lg font-heading font-bold uppercase tracking-wider text-sm text-white shadow-md shadow-primary-500/20 transition-all"
              >
                {t("match.continue")}
                <ChevronRight className="w-4 h-4" />
              </button>
            </>
          )}
        </div>
      </div>

      {/* Tab Bar */}
      <div className="bg-white dark:bg-navy-800 border-b border-gray-200 dark:border-navy-700 transition-colors duration-300">
        <div className="px-6">
          <div className="flex gap-1" role="tablist">
            {tabs.map((tab) => (
              <button
                key={tab.id}
                id={`${reportId}-tab-${tab.id}`}
                type="button"
                role="tab"
                aria-selected={activeTab === tab.id}
                aria-controls={`${reportId}-tabpanel-${tab.id}`}
                onClick={() => setActiveTab(tab.id)}
                className={`flex items-center gap-2 px-5 py-3 text-sm font-heading font-bold uppercase tracking-wider border-b-2 transition-colors ${
                  activeTab === tab.id
                    ? "border-primary-500 text-primary-600 dark:text-primary-400"
                    : "border-transparent text-gray-500 dark:text-gray-400 hover:text-gray-700 dark:hover:text-gray-200"
                }`}
              >
                {tab.icon}
                {tab.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Tab Content */}
      <div className="flex-1 overflow-auto">
        <div className="px-6 py-6">
          {/* Team Talk Tab */}
          {!isSpectator && userSide && (
            <div
              id={`${reportId}-tabpanel-teamTalk`}
              role="tabpanel"
              aria-labelledby={`${reportId}-tab-teamTalk`}
              hidden={activeTab !== "teamTalk"}
              className="max-w-2xl mx-auto"
            >
              <div className="rounded-xl border border-line bg-panel p-6 shadow-sm">
                <div className="flex items-center gap-2 mb-4">
                  <MessageCircle aria-hidden="true" className="w-4 h-4 text-fg-muted" />
                  <h3 className="text-caption font-heading font-bold uppercase tracking-label text-fg-muted">
                    {t("match.postMatchTeamTalk")}
                  </h3>
                </div>
                <p className="mb-4 text-body text-fg-muted">{t("interaction.postMatchPrompt")}</p>
                {fixtureRef ? (
                  <div className="flex flex-wrap items-start gap-4">
                    <InteractionLauncher
                      target={{
                        kind: "postMatchTalk",
                        competitionId: fixtureRef.competitionId,
                        fixtureId: fixtureRef.fixtureId,
                      }}
                      onGameUpdate={onGameUpdate}
                    />
                    <InteractionLauncher
                      target={{
                        kind: "postMatchPress",
                        competitionId: fixtureRef.competitionId,
                        fixtureId: fixtureRef.fixtureId,
                      }}
                      onGameUpdate={onGameUpdate}
                    />
                  </div>
                ) : null}
              </div>
            </div>
          )}

          {/* Match Report Tab */}
          <div
            id={`${reportId}-tabpanel-matchReport`}
            role="tabpanel"
            aria-labelledby={`${reportId}-tab-matchReport`}
            hidden={activeTab !== "matchReport"}
            className="grid grid-cols-2 gap-6"
          >
            {/* The analysis reads the stored record, so it is offered once there is one. */}
            {storedResult && fixtureRef ? (
              <div className="col-span-2">
                <MatchAnalysisButton gameState={gameState} fixtureId={fixtureRef.fixtureId} />
              </div>
            ) : null}

            {/* Scorers */}
            <section
              aria-labelledby={scorersHeadingId}
              className="bg-white dark:bg-navy-800 rounded-xl border border-gray-200 dark:border-navy-700 shadow-sm p-4 transition-colors duration-300"
            >
              <h3
                id={scorersHeadingId}
                className="text-xs font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400 mb-3"
              >
                {t("match.scorers")}
              </h3>
              {renderScorers(snapshot, timeline, "Home", t)}
              {renderScorers(snapshot, timeline, "Away", t)}
              {keyEvents.filter((e) => e.event_type === "Goal" || e.event_type === "PenaltyGoal")
                .length === 0 && (
                <p className="text-xs text-gray-600 dark:text-gray-500">{t("match.noGoals")}</p>
              )}
            </section>

            {/* Quick Stats */}
            <div className="bg-white dark:bg-navy-800 rounded-xl border border-gray-200 dark:border-navy-700 shadow-sm p-4 transition-colors duration-300">
              <div className="flex items-center gap-2 mb-3">
                <BarChart3 className="w-4 h-4 text-gray-500 dark:text-gray-400" />
                <h3 className="text-xs font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400">
                  {t("match.quickStats")}
                </h3>
              </div>
              <div className="flex justify-center mb-3">
                <PossessionDonut
                  homePct={snapshot.home_possession_pct}
                  awayPct={snapshot.away_possession_pct}
                  homeTeamName={snapshot.home_team.name}
                  awayTeamName={snapshot.away_team.name}
                  homeColor={homeTeamColor}
                  awayColor={awayTeamColor}
                  label={t("match.possession")}
                  available={snapshot.possession_available !== false}
                  unavailableLabel={t("match.possessionUnavailable")}
                />
              </div>
              <QuickStat
                homeName={snapshot.home_team.name}
                awayName={snapshot.away_team.name}
                label={t("match.shots")}
                home={stats.home.shots}
                away={stats.away.shots}
              />
              <QuickStat
                homeName={snapshot.home_team.name}
                awayName={snapshot.away_team.name}
                label={t("match.shotsOnTarget")}
                home={stats.home.shotsOnTarget}
                away={stats.away.shotsOnTarget}
              />
              <QuickStat
                homeName={snapshot.home_team.name}
                awayName={snapshot.away_team.name}
                label={t("match.fouls")}
                home={stats.home.fouls}
                away={stats.away.fouls}
              />
              <QuickStat
                homeName={snapshot.home_team.name}
                awayName={snapshot.away_team.name}
                label={t("match.corners")}
                home={stats.home.corners}
                away={stats.away.corners}
              />
              <QuickStat
                homeName={snapshot.home_team.name}
                awayName={snapshot.away_team.name}
                label={t("match.yellowCards")}
                home={stats.home.yellowCards}
                away={stats.away.yellowCards}
              />
              <QuickStat
                homeName={snapshot.home_team.name}
                awayName={snapshot.away_team.name}
                label={t("match.redCards")}
                home={stats.home.redCards}
                away={stats.away.redCards}
              />
            </div>

            {/* Key Events */}
            <div className="bg-white dark:bg-navy-800 rounded-xl border border-gray-200 dark:border-navy-700 shadow-sm p-4 transition-colors duration-300">
              <h3 className="text-xs font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400 mb-3">
                {t("match.matchEvents")}
              </h3>
              {keyEvents.length === 0 ? (
                <p className="text-xs text-gray-600 dark:text-gray-500">{t("match.quietMatch")}</p>
              ) : (
                <div className="flex flex-col gap-2">
                  {keyEvents.map((evt, i) => {
                    const display = getEventDisplay(evt);
                    return (
                      <div key={i} className="flex items-center gap-2 text-xs">
                        <span className="text-gray-600 dark:text-gray-500 tabular-nums w-6 text-right font-heading">
                          {evt.minute}'
                        </span>
                        <span>{display.icon}</span>
                        <span className={`${display.color} font-medium truncate flex-1`}>
                          {goalPlayerLabel(snapshot, evt, t)}
                        </span>
                        <MatchEventSideBadge
                          side={evt.side}
                          homeTeam={homeTeam}
                          awayTeam={awayTeam}
                        />
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Substitutions */}
            {snapshot.substitutions.length > 0 && (
              <section
                aria-labelledby={substitutionsHeadingId}
                className="bg-white dark:bg-navy-800 rounded-xl border border-gray-200 dark:border-navy-700 shadow-sm p-4 transition-colors duration-300"
              >
                <h3
                  id={substitutionsHeadingId}
                  className="text-xs font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400 mb-3"
                >
                  {t("match.substitutions")}
                </h3>
                <div className="flex flex-col gap-2">
                  {snapshot.substitutions.map((sub, i) => (
                    <div key={i} className="flex items-center gap-2 text-xs">
                      <span className="text-gray-600 dark:text-gray-500 tabular-nums w-6 text-right font-heading">
                        {sub.minute}'
                      </span>
                      <span className="text-green-400">↑</span>
                      <span className="text-gray-700 dark:text-gray-300 truncate flex-1">
                        {getPlayerName(snapshot, sub.player_on_id)}
                      </span>
                      <span className="text-red-400">↓</span>
                      <span className="text-gray-500 dark:text-gray-400 truncate">
                        {getPlayerName(snapshot, sub.player_off_id)}
                      </span>
                    </div>
                  ))}
                </div>
              </section>
            )}
          </div>

          {/* Player Ratings Tab */}
          <div
            id={`${reportId}-tabpanel-playerRatings`}
            role="tabpanel"
            aria-labelledby={`${reportId}-tab-playerRatings`}
            hidden={activeTab !== "playerRatings"}
            className="grid grid-cols-2 gap-6"
          >
            {(["Home", "Away"] as const).map((side) => (
              <PlayerRatingsPanel
                key={side}
                snapshot={snapshot}
                side={side}
                teamColor={side === "Home" ? homeTeamColor : awayTeamColor}
                userSide={userSide}
              />
            ))}
          </div>

          {/* Tactics Tab */}
          <div
            id={`${reportId}-tabpanel-tactics`}
            role="tabpanel"
            aria-labelledby={`${reportId}-tab-tactics`}
            hidden={activeTab !== "tactics"}
            className="grid grid-cols-2 gap-6"
          >
            {/* Goal Sources — spans both columns */}
            {(() => {
              // How a goal came about needs the corner or free kick before it: the stored report
              // keeps goals, not the build-up, so a match not played out live cannot say.
              if (!liveTimelineIsComplete) {
                return (
                  <div className="col-span-2 bg-white dark:bg-navy-800 rounded-xl border border-gray-200 dark:border-navy-700 shadow-sm p-4 transition-colors duration-300">
                    <h3 className="text-xs font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400 mb-3">
                      {t("match.goalSources")}
                    </h3>
                    <p className="text-caption text-fg-muted">{t("match.statNotRecorded")}</p>
                  </div>
                );
              }
              const homeSrc = computeGoalSources(reportEvents, "Home");
              const awaySrc = computeGoalSources(reportEvents, "Away");
              const homeTotal =
                homeSrc.openPlay + homeSrc.corners + homeSrc.freekicks + homeSrc.penalties || 1;
              const awayTotal =
                awaySrc.openPlay + awaySrc.corners + awaySrc.freekicks + awaySrc.penalties || 1;
              const sourceKeys: { key: keyof typeof homeSrc; label: string }[] = [
                { key: "openPlay", label: t("match.openPlay") },
                { key: "corners", label: t("match.cornersGoals") },
                { key: "freekicks", label: t("match.freekickGoals") },
                { key: "penalties", label: t("match.penaltyGoals") },
              ];
              return (
                <div className="col-span-2 bg-white dark:bg-navy-800 rounded-xl border border-gray-200 dark:border-navy-700 shadow-sm p-4 transition-colors duration-300">
                  <div className="flex items-center gap-2 mb-3">
                    <BarChart3 className="w-4 h-4 text-gray-500 dark:text-gray-400" />
                    <h3 className="text-xs font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400">
                      {t("match.goalSources")}
                    </h3>
                  </div>
                  <div className="space-y-2">
                    {sourceKeys.map(({ key, label }) => {
                      const hv = homeSrc[key];
                      const av = awaySrc[key];
                      const homePct = Math.round((hv / homeTotal) * 100);
                      const awayPct = Math.round((av / awayTotal) * 100);
                      const rowTotal = hv + av;
                      const homeBarPct = rowTotal > 0 ? Math.round((hv / rowTotal) * 100) : 0;
                      const awayBarPct = rowTotal > 0 ? 100 - homeBarPct : 0;
                      return (
                        <div key={key} className="mb-1 last:mb-0">
                          <div className="flex justify-between text-xs mb-0.5">
                            <span className="font-heading font-bold text-primary-400 tabular-nums">
                              {hv} <span className="font-normal text-gray-500">({homePct}%)</span>
                            </span>
                            <span className="text-gray-600 dark:text-gray-500 font-heading uppercase tracking-wider text-[10px]">
                              {label}
                            </span>
                            <span className="font-heading font-bold text-indigo-400 tabular-nums">
                              <span className="font-normal text-gray-500">({awayPct}%)</span> {av}
                            </span>
                          </div>
                          <div className="flex h-1 bg-gray-300 dark:bg-navy-700 rounded-full overflow-hidden">
                            <div
                              className="h-full bg-primary-500"
                              style={{ width: `${homeBarPct}%` }}
                            />
                            <div
                              className="h-full bg-indigo-500"
                              style={{ width: `${awayBarPct}%` }}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>
              );
            })()}

            {/* Player roles per side */}
            {(["Home", "Away"] as const).map((side) => {
              const team = side === "Home" ? snapshot.home_team : snapshot.away_team;
              const teamColor = side === "Home" ? homeTeamColor : awayTeamColor;
              return (
                <div
                  key={side}
                  className="bg-white dark:bg-navy-800 rounded-xl border border-gray-200 dark:border-navy-700 shadow-sm p-4 transition-colors duration-300"
                >
                  <div className="flex items-center gap-2 mb-1">
                    <div
                      className="w-2 h-2 rounded-full shrink-0"
                      style={{ backgroundColor: teamColor }}
                    />
                    <h3 className="text-xs font-heading font-bold uppercase tracking-widest text-gray-500 dark:text-gray-400">
                      {team.name}
                    </h3>
                  </div>
                  <p className="text-[10px] text-gray-500 dark:text-gray-500 font-heading uppercase tracking-wider mb-3">
                    {team.formation} ·{" "}
                    {t(`common.playStyles.${team.play_style}` as never, team.play_style)}
                  </p>
                  <div className="flex flex-col gap-0.5 max-h-52 overflow-auto">
                    {team.players.map((p) => (
                      <div key={p.id} className="flex items-center gap-2 text-xs py-0.5">
                        <span className="text-gray-500 dark:text-gray-500 text-[10px] font-heading uppercase w-6 shrink-0">
                          {p.position.charAt(0)}
                        </span>
                        <span className="text-gray-700 dark:text-gray-300 truncate flex-1">
                          {p.name}
                        </span>
                        <span className="text-gray-500 dark:text-gray-400 text-[10px] font-heading shrink-0">
                          {t(
                            `tactics.playerRoles.${p.role ?? "Standard"}` as never,
                            p.role ?? "Standard",
                          )}
                        </span>
                      </div>
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
