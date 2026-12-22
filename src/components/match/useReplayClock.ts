import { useCallback, useEffect, useRef, useState } from "react";

/** How often the picture is refreshed while the replay runs. */
const TICK_MS = 50;
/**
 * The most real time one tick may cover. A window the system had put to sleep resumes where it
 * was instead of jumping to the end of the match.
 */
const LONGEST_TICK_MS = 1_000;

export interface ReplayClock<Speed extends number> {
  time: number;
  playing: boolean;
  speed: Speed;
  setSpeed: (speed: Speed) => void;
  /** Plays or pauses; at the end, starts again from the beginning. */
  toggle: () => void;
  /** Moves to an instant, kept inside the recording. A running replay runs on from there. */
  seek: (time: number) => void;
}

/**
 * The one clock of a replay. It counts the real time that has passed (a monotonic clock, not the
 * number of ticks), so a slow repaint makes the picture coarser and never the match slower.
 */
export function useReplayClock<Speed extends number>(
  start: number,
  end: number,
  initialSpeed: Speed,
): ReplayClock<Speed> {
  const [time, setTime] = useState(start);
  const [playing, setPlaying] = useState(true);
  const [speed, setSpeed] = useState<Speed>(initialSpeed);
  // Read by the ticks without restarting them.
  const speedNow = useRef(speed);
  speedNow.current = speed;

  useEffect(() => {
    if (!playing) return;
    let before = performance.now();
    const timer = window.setInterval(() => {
      const now = performance.now();
      const passed = Math.min(LONGEST_TICK_MS, Math.max(0, now - before));
      before = now;
      setTime((current) => Math.min(end, current + passed * speedNow.current));
    }, TICK_MS);
    return () => window.clearInterval(timer);
  }, [playing, end]);

  useEffect(() => {
    if (playing && time >= end) setPlaying(false);
  }, [playing, time, end]);

  const toggle = useCallback(() => {
    if (time >= end) {
      setTime(start);
      setPlaying(true);
      return;
    }
    setPlaying((running) => !running);
  }, [time, start, end]);

  const seek = useCallback(
    (target: number) => setTime(Math.min(end, Math.max(start, target))),
    [start, end],
  );

  return { time, playing, speed, setSpeed, toggle, seek };
}
