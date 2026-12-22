import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TeamData } from "../../store/gameStore";
import MatchScreenLayout from "./MatchScreenLayout";
import {
  frameAtOrBefore,
  parseM12Replay,
  playersOnPitch,
  type Replay,
  type ReplayRejection,
} from "./m12Replay";
import { goalLineNearest } from "./livePlayback";
import ReplayEventFeed from "./ReplayEventFeed";
import ReplayPlaybackBar from "./ReplayPlaybackBar";
import ReplayViews, { type ViewId } from "./ReplayViews";
import { buildFeed, feedAt } from "./replayDerived";
import { resolveReplayTeamName } from "./replayNames";
import { jumpTargets, nextMoment, pictureAt, previousMoment, replayMinute } from "./replayClock";
import { drawPitch } from "./replayPitch";
import { useReplayClock } from "./useReplayClock";

const PLAYBACK_SPEEDS = [0.5, 1, 2, 4, 8, 16] as const;
type PlaybackSpeed = (typeof PLAYBACK_SPEEDS)[number];
const VISIBLE_EVENTS = 8;
/** How long a goal stays announced above the pitch, in replay time. */
const GOAL_BANNER_MS = 8_000;
/** The least real time it stays, whatever the speed. */
const GOAL_BANNER_READING_MS = 4_000;
/** Above this speed the events are shown but not read out one after another. */
const FASTEST_ANNOUNCED_SPEED = 1;
/** The panels other than the pitch are derived again at most this often, in replay time. */
const PANEL_STEP_MS = 500;

interface M12ReplayViewerProps {
  replayJson: string;
  onFinish: () => void | Promise<void>;
  onBack?: () => void;
  /** A completed match: "back" only closes the viewer, nothing is finalised. */
  readOnly?: boolean;
  /** Player id -> display name. Ids are shown only when a name is unknown. */
  playerNames?: Readonly<Record<string, string>>;
  /** Ids of the home side's players, when the roster order cannot be trusted. */
  homePlayerIds?: ReadonlySet<string>;
  /** The game's clubs, to put names on the scoreboard in place of the ids the replay carries. */
  teams?: ReadonlyArray<Pick<TeamData, "id" | "name">>;
}

const REJECTION_MESSAGE_KEY: Record<ReplayRejection, string> = {
  unreadable: "match.replayUnavailable",
  malformed: "match.replayUnavailable",
  inconsistentFrames: "match.replayUnavailable",
  unsupportedSchema: "match.replayUnsupportedSchema",
  noFrames: "match.replayNoFrames",
};

function ReplayUnavailable({ messageKey, onClose }: { messageKey: string; onClose?: () => void }) {
  const { t } = useTranslation();
  return (
    <main className="min-h-screen bg-page p-4 text-fg">
      <div
        className="mx-auto max-w-2xl rounded border border-danger-solid bg-danger-tint p-4"
        role="alert"
      >
        <p>{t(messageKey)}</p>
        {onClose && (
          <button
            type="button"
            onClick={onClose}
            className="mt-3 rounded bg-panel px-4 py-2 text-body focus:outline-none focus-visible:ring-2 focus-visible:ring-focus"
          >
            {t("match.backToSchedule")}
          </button>
        )}
      </div>
    </main>
  );
}

/** Leaving the replay: one request at a time, and a failure is said. */
function useFinish(onFinish: () => void | Promise<void>) {
  const [finishing, setFinishing] = useState(false);
  const [finishError, setFinishError] = useState(false);
  const inFlight = useRef(false);
  const finish = useCallback(async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    setFinishing(true);
    setFinishError(false);
    try {
      await onFinish();
    } catch {
      setFinishError(true);
    } finally {
      inFlight.current = false;
      setFinishing(false);
    }
  }, [onFinish]);
  return { finishing, finishError, finish: () => void finish() };
}

export default function M12ReplayViewer(props: M12ReplayViewerProps) {
  const { replayJson, onBack, onFinish, readOnly = false } = props;
  const parsed = useMemo(() => parseM12Replay(replayJson), [replayJson]);
  // Another document is another match: its player starts afresh, at its own kick-off.
  const documents = useRef({ json: replayJson, count: 0 });
  if (documents.current.json !== replayJson) {
    documents.current = { json: replayJson, count: documents.current.count + 1 };
  }
  if (!parsed.ok) {
    const close = onBack ?? (readOnly ? onFinish : undefined);
    return (
      <ReplayUnavailable
        messageKey={REJECTION_MESSAGE_KEY[parsed.reason]}
        onClose={close ? () => void close() : undefined}
      />
    );
  }
  return <ReplayPlayer {...props} key={documents.current.count} replay={parsed.replay} />;
}

/** The end of the recording: its last frame, or a shoot-out recorded after it. */
function endOf(replay: Replay, feedEnd: number): number {
  return Math.max(replay.frames[replay.frames.length - 1].t_ms, feedEnd);
}

function ReplayPlayer({
  replay,
  onFinish,
  readOnly = false,
  playerNames,
  homePlayerIds,
  teams = [],
}: Omit<M12ReplayViewerProps, "replayJson" | "onBack"> & { replay: Replay }) {
  const { t } = useTranslation();
  const [view, setView] = useState<ViewId>("pitch");
  const canvas = useRef<HTMLCanvasElement>(null);
  // The replay takes the place of the screen it was opened from: the keyboard and a screen reader
  // start on it, not on the page behind the button that has gone.
  const opening = useRef<HTMLElement>(null);
  useEffect(() => opening.current?.focus(), []);
  const feed = useMemo(() => buildFeed(replay), [replay]);
  const start = replay.frames[0].t_ms;
  const end = endOf(replay, feed[feed.length - 1]?.t_ms ?? 0);
  const clock = useReplayClock<PlaybackSpeed>(start, end, 1);
  const { time, speed } = clock;
  const { finishing, finishError, finish } = useFinish(onFinish);

  const frame = frameAtOrBefore(replay.frames, time);
  const picture = useMemo(
    () => pictureAt(replay.frames, replay.frames.indexOf(frame), time),
    [replay, frame, time],
  );
  const onPitch = useMemo(
    () => playersOnPitch(picture, replay.roster, homePlayerIds, replay.homeRosterSize),
    [picture, replay, homePlayerIds],
  );
  const homeOnPitch = onPitch.filter((player) => player.side === "home").length;
  const awayOnPitch = onPitch.length - homeOnPitch;
  const targets = useMemo(() => jumpTargets(feed, start, speed), [feed, start, speed]);
  // The goal crossed in the last few seconds of replay time, to announce it and light its goal.
  const goals = useMemo(() => replay.events.filter((event) => event.type === "goal"), [replay]);
  const lastGoal = goals.filter((goal) => goal.t_ms <= time).pop();
  const bannerMs = Math.max(GOAL_BANNER_MS, GOAL_BANNER_READING_MS * speed);
  const recentGoal = lastGoal && time - lastGoal.t_ms <= bannerMs ? lastGoal : null;
  const flashGoalX = recentGoal?.position ? goalLineNearest(recentGoal.position.x) : undefined;

  // Painted when the picture changes, or when the canvas comes back with its view.
  useEffect(() => {
    if (!canvas.current) return;
    const rectangle = canvas.current.getBoundingClientRect();
    const width = rectangle.width || 960;
    const height = rectangle.height || 540;
    const ratio = window.devicePixelRatio || 1;
    canvas.current.width = width * ratio;
    canvas.current.height = height * ratio;
    const context = canvas.current.getContext("2d");
    if (!context) return;
    context.scale(ratio, ratio);
    drawPitch(context, width, height, { frame: picture, onPitch, flashGoalX });
  }, [picture, onPitch, flashGoalX, view]);

  const teamNames = {
    home: resolveReplayTeamName(replay.home_team, teams) ?? t("match.replayTeam.home"),
    away: resolveReplayTeamName(replay.away_team, teams) ?? t("match.replayTeam.away"),
  };
  // An id is never shown: a player the game cannot name is "a player".
  const nameOf = (playerId: string | undefined): string =>
    (playerId !== undefined ? playerNames?.[playerId] : undefined) ??
    t("match.replayUnknownPlayer");
  const minute = replayMinute(time);
  const panelTime = time >= end ? end : Math.floor(time / PANEL_STEP_MS) * PANEL_STEP_MS;
  const entries = feedAt(feed, time, VISIBLE_EVENTS);
  const header = (
    <div className="flex items-center justify-between py-3 font-heading text-title uppercase tracking-label">
      <span>
        {teamNames.home} {frame.score.home} – {frame.score.away} {teamNames.away}
      </span>
      <span>{minute}</span>
    </div>
  );

  return (
    <MatchScreenLayout
      header={header}
      headerContentClassName="max-w-7xl"
      contentClassName="px-6 py-4"
    >
      <section
        ref={opening}
        tabIndex={-1}
        aria-label={t("match.replayRegion", { home: teamNames.home, away: teamNames.away })}
        className="mx-auto max-w-7xl rounded border border-line bg-panel p-4 text-fg focus:outline-none"
      >
        <p role="note" className="mb-3 rounded bg-sunken px-3 py-2 text-body text-fg-muted">
          {t(readOnly ? "match.replayBanner.completed" : "match.replayBanner.pending")}
        </p>
        {recentGoal ? (
          <p
            role="status"
            className="mb-3 rounded bg-warning-tint px-3 py-2 text-center font-heading text-heading font-bold uppercase tracking-label"
          >
            {t("match.replayGoalBanner", {
              player: nameOf(recentGoal.scorer),
              minute: replayMinute(recentGoal.t_ms),
            })}
          </p>
        ) : null}
        <ReplayViews
          replay={replay}
          frame={frame}
          time={panelTime}
          minute={minute}
          view={view}
          onViewChange={setView}
          canvasRef={canvas}
          playersOnPitch={{ home: homeOnPitch, away: awayOnPitch }}
          homePlayerIds={homePlayerIds}
          teamNames={teamNames}
          nameOf={nameOf}
        />
        <ReplayPlaybackBar
          clock={clock}
          speeds={PLAYBACK_SPEEDS}
          start={start}
          end={end}
          minute={minute}
          previous={previousMoment(targets, time, speed)}
          next={nextMoment(targets, time)}
          finishing={finishing}
          finishLabelKey={readOnly ? "match.backToSchedule" : "match.goToResult"}
          onFinish={finish}
        />
        {finishError && (
          <p className="mt-3 text-body text-danger" role="alert">
            {t("match.m12SimulationFailed")}
          </p>
        )}
        <div className="mt-4 border-t border-line pt-3">
          <ReplayEventFeed
            entries={entries}
            teamNames={teamNames}
            nameOf={nameOf}
            minuteLabel={replayMinute}
            announce={speed <= FASTEST_ANNOUNCED_SPEED && !clock.moved}
          />
        </div>
      </section>
    </MatchScreenLayout>
  );
}
