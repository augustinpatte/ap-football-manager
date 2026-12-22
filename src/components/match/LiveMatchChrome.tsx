import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { InteractiveView } from "../../services/interactiveMatchService";
import { Badge, Button, Checkbox, SegmentedControl } from "../ui";
import type { DirectorSnapshot } from "./liveDirector";
import { HIGHLIGHT_MODES, type HighlightMode, type PlaybackSpeed, SPEEDS } from "./livePlayback";
import { MatchSaveControls } from "./MatchSaveControls";
import type { MatchSaveStatus } from "./useMatchSave";

/**
 * The match stands at a break: reached just now, or found there in a career reopened at one (the
 * engine then says so in the frame, with no stop of its own to report).
 */
function atBreak(snapshot: DirectorSnapshot): boolean {
  return (
    snapshot.status === "break" ||
    (snapshot.status === "paused" && snapshot.frameState === "half_time")
  );
}

/** What each break is, and what comes after it, by the period that has just ended. */
const BREAKS: Record<string, { phase: string; next: string }> = {
  first_half: { phase: "match.halfTime", next: "match.liveView.startSecondHalf" },
  second_half: { phase: "match.liveView.beforeExtraTime", next: "match.liveView.startExtraTime" },
  extra_time_first: {
    phase: "match.extraTimeHalfTime",
    next: "match.liveView.startExtraTimeSecond",
  },
};

function breakOf(snapshot: DirectorSnapshot) {
  return BREAKS[snapshot.period ?? "first_half"] ?? BREAKS.first_half;
}

/** The phase of the match as a person names it, from what the picture shows. */
export function phaseLabelKey(snapshot: DirectorSnapshot): string {
  if (snapshot.status === "finished") return "match.fullTime";
  if (snapshot.frameState === "half_time" || snapshot.status === "break") {
    return breakOf(snapshot).phase;
  }
  if (snapshot.status === "loading") return "match.liveView.status.loading";
  if (snapshot.status === "paused" && snapshot.playheadMs === 0) {
    return "match.liveView.kickoffPending";
  }
  if (snapshot.status === "paused" || snapshot.status === "pausing") return "match.paused";
  return "match.live";
}

interface ScoreboardProps {
  homeName: string;
  awayName: string;
  snapshot: DirectorSnapshot;
  /** A goal just shown, in words, announced once through the status line. */
  announcement?: string | null;
}

/** The scoreboard: the score and clock are the picture's, never the engine's head, so they match what is drawn. */
export function LiveScoreboard({ homeName, awayName, snapshot, announcement }: ScoreboardProps) {
  const { t } = useTranslation();
  const clock = snapshot.view?.clock;
  const addedTime =
    clock && clock.added_time_ms !== null && snapshot.period === snapshot.view?.session.period
      ? Math.round(clock.added_time_ms / 60_000)
      : null;
  const phase = t(phaseLabelKey(snapshot));
  return (
    <header className="bg-chrome px-6 py-4 text-on-brand">
      <h1 className="sr-only">{t("match.interactive.heading")}</h1>
      <div className="flex items-center justify-center gap-6 font-heading text-title uppercase tracking-label">
        <span>{homeName}</span>
        <span data-testid="live-score">
          {snapshot.score.home} – {snapshot.score.away}
        </span>
        <span>{awayName}</span>
      </div>
      <p className="mt-1 flex items-center justify-center gap-2 text-center text-body">
        <span data-testid="live-clock">{snapshot.clock}</span>
        <Badge variant="neutral">{phase}</Badge>
        {addedTime !== null && addedTime > 0 && (
          <Badge variant="accent">{t("match.liveView.addedTime", { minutes: addedTime })}</Badge>
        )}
      </p>
      {/* One status line that changes only when the score or the phase does, not with the clock. */}
      <p role="status" className="sr-only">
        {`${homeName} ${snapshot.score.home}, ${awayName} ${snapshot.score.away}, ${phase}`}
        {announcement ? `. ${announcement}` : ""}
      </p>
    </header>
  );
}

/** What the controls need of the career-level save: where it stands and the two ways to start it. */
export interface SaveControls {
  status: MatchSaveStatus;
  /** A save or exit is running: nothing else may move the match. */
  busy: boolean;
  onSave: () => void;
  onSaveAndExit: () => void;
}

interface ControlsProps {
  snapshot: DirectorSnapshot;
  view: InteractiveView | null;
  finishing: boolean;
  save: SaveControls;
  onTogglePlay: () => void;
  onSkip: () => void;
  onSpeed: (speed: PlaybackSpeed) => void;
  onMode: (mode: HighlightMode) => void;
  onAssistant: (active: boolean) => void;
  onFinish: () => void;
}

export function playLabelKey(snapshot: DirectorSnapshot): string {
  if (snapshot.status === "playing") return "match.pause";
  if (atBreak(snapshot)) return breakOf(snapshot).next;
  return snapshot.playheadMs === 0 ? "match.interactive.play" : "match.interactive.resume";
}

/** Play, pause, speed, highlights, skip, the assistant and finishing: the controls of one match. */
export function LiveControls({
  snapshot,
  view,
  finishing,
  save,
  onTogglePlay,
  onSkip,
  onSpeed,
  onMode,
  onAssistant,
  onFinish,
}: ControlsProps) {
  const { t } = useTranslation();
  const speedLabel = useId();
  const modeLabel = useId();
  const finished = snapshot.status === "finished";
  const loading = snapshot.status === "loading";
  const held = save.busy;
  return (
    <section
      aria-label={t("match.liveView.controls")}
      className="flex flex-wrap items-end gap-4 border-b border-line bg-sunken px-6 py-3"
    >
      <Button size="sm" onClick={onTogglePlay} disabled={finished || loading || held}>
        {t(playLabelKey(snapshot))}
      </Button>
      <Button size="sm" variant="outline" onClick={onSkip} disabled={finished || loading || held}>
        {t("match.liveView.skip")}
      </Button>
      <div className="flex flex-col gap-1">
        <span id={speedLabel} className="text-caption text-fg-muted">
          {t("match.simSpeed")}
        </span>
        <SegmentedControl
          labelledBy={speedLabel}
          emphasis={snapshot.status === "playing" ? "strong" : "outlined"}
          value={String(snapshot.speed)}
          onChange={(value) => onSpeed(Number(value) as PlaybackSpeed)}
          options={SPEEDS.map((speed) => ({ value: String(speed), label: `${speed}×` }))}
        />
      </div>
      <div className="flex flex-col gap-1">
        <span id={modeLabel} className="text-caption text-fg-muted">
          {t("match.liveView.mode")}
        </span>
        <SegmentedControl
          labelledBy={modeLabel}
          emphasis="outlined"
          value={snapshot.mode}
          onChange={(value) => onMode(value as HighlightMode)}
          options={HIGHLIGHT_MODES.map((mode) => ({
            value: mode,
            label: t(`match.liveView.modes.${mode}`),
          }))}
        />
      </div>
      {view && view.user_side !== null && (
        <div className="flex flex-col gap-1">
          <div className="flex items-center gap-2 text-body text-fg">
            <Checkbox
              id="interactive-assistant"
              checked={view.assistant_active}
              disabled={(!view.assistant_available && !view.assistant_active) || !snapshot.canOrder}
              onChange={(event) => onAssistant(event.target.checked)}
              aria-describedby="assistant-hint"
            />
            <label htmlFor="interactive-assistant">{t("match.interactive.assistant")}</label>
          </div>
          <span id="assistant-hint" className="text-caption text-fg-muted">
            {view.assistant_available
              ? t("match.interactive.assistantHint")
              : t("match.interactive.assistantUnavailable")}
          </span>
        </div>
      )}
      <div className="ml-auto flex flex-wrap items-start gap-4">
        <MatchSaveControls
          status={save.status}
          disabled={finishing}
          onSave={save.onSave}
          onSaveAndExit={save.onSaveAndExit}
        />
        <Button
          id="interactive-finish"
          size="sm"
          onClick={onFinish}
          disabled={!finished || finishing || held}
          aria-busy={finishing}
        >
          {t("match.interactive.finish")}
        </Button>
      </div>
    </section>
  );
}
