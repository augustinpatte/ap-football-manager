import { Pause, Play, RotateCcw, SkipBack, SkipForward } from "lucide-react";
import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import { Button, Select } from "../ui";
import { recordingTime } from "./replayClock";
import type { ReplayClock } from "./useReplayClock";

interface ReplayPlaybackBarProps<Speed extends number> {
  clock: ReplayClock<Speed>;
  speeds: readonly Speed[];
  start: number;
  end: number;
  /** The match minute on screen, read out by the timeline. */
  minute: string;
  /** The goal, card or period before and after this instant, when there is one. */
  previous: number | undefined;
  next: number | undefined;
  finishing: boolean;
  /** "Back to the schedule" for a replay of a finished match, "go to result" before one counts. */
  finishLabelKey: string;
  onFinish: () => void;
}

const SMALL_STEP_MS = 10_000;
const LARGE_STEP_MS = 5 * 60_000;

/** The timeline's keys, in match time: the browser's own step would be a thousandth of a second. */
function keyTarget(key: string, time: number, start: number, end: number): number | null {
  switch (key) {
    case "ArrowLeft":
    case "ArrowDown":
      return time - SMALL_STEP_MS;
    case "ArrowRight":
    case "ArrowUp":
      return time + SMALL_STEP_MS;
    case "PageDown":
      return time - LARGE_STEP_MS;
    case "PageUp":
      return time + LARGE_STEP_MS;
    case "Home":
      return start;
    case "End":
      return end;
    default:
      return null;
  }
}

/** The one clock every view of the replay shares: play, speed, seek, jump and leave. */
export default function ReplayPlaybackBar<Speed extends number>({
  clock,
  speeds,
  start,
  end,
  minute,
  previous,
  next,
  finishing,
  finishLabelKey,
  onFinish,
}: ReplayPlaybackBarProps<Speed>) {
  const { t } = useTranslation();
  const { time, playing, speed } = clock;
  const ended = time >= end;
  const Icon = ended ? RotateCcw : playing ? Pause : Play;
  const jump = (target: number | undefined) => target !== undefined && clock.seek(target);
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    const target = keyTarget(event.key, time, start, end);
    if (target === null) return;
    event.preventDefault();
    clock.seek(target);
  };

  return (
    <div className="mt-3 flex flex-wrap items-center gap-3">
      <Button onClick={clock.toggle}>
        <Icon className="mr-2 inline h-4 w-4" aria-hidden="true" />
        {t(ended ? "match.replayAgain" : playing ? "match.pauseReplay" : "match.playReplay")}
      </Button>
      <Button
        variant="outline"
        aria-label={t("match.replayPreviousMoment")}
        title={t("match.replayPreviousMoment")}
        aria-disabled={previous === undefined}
        onClick={() => jump(previous)}
      >
        <SkipBack className="h-4 w-4" aria-hidden="true" />
      </Button>
      <Button
        variant="outline"
        aria-label={t("match.replayNextMoment")}
        title={t("match.replayNextMoment")}
        aria-disabled={next === undefined}
        onClick={() => jump(next)}
      >
        <SkipForward className="h-4 w-4" aria-hidden="true" />
      </Button>
      <div className="flex items-center gap-2 text-body">
        <span aria-hidden="true">{t("match.replaySpeed")}</span>
        <Select
          aria-label={t("match.replaySpeed")}
          selectSize="sm"
          value={speed}
          onChange={(event) => clock.setSpeed(Number(event.target.value) as Speed)}
        >
          {speeds.map((value) => (
            <option key={value} value={value}>
              {value}×
            </option>
          ))}
        </Select>
      </div>
      <input
        aria-label={t("match.replayTimeline")}
        aria-valuetext={minute}
        type="range"
        min={start}
        max={end}
        value={time}
        onChange={(event) => clock.seek(Number(event.target.value))}
        onKeyDown={onKeyDown}
        onPointerDown={clock.hold}
        className="min-w-48 flex-1 rounded accent-primary-500 focus:outline-none focus-visible:ring-2 focus-visible:ring-focus"
      />
      <span className="font-heading text-body tabular-nums text-fg-muted" data-testid="replay-time">
        {recordingTime(time - start)} / {recordingTime(end - start)}
      </span>
      <Button variant="accent" onClick={onFinish} disabled={finishing} aria-busy={finishing}>
        {t(finishLabelKey)}
      </Button>
    </div>
  );
}
