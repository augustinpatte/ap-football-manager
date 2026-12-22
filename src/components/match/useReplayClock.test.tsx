import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useReplayClock } from "./useReplayClock";

const run = (ms: number) => act(() => void vi.advanceTimersByTime(ms));
const clockOf = (end = 100_000, speed = 1) =>
  renderHook(() => useReplayClock<number>(0, end, speed)).result;

describe("useReplayClock", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  /** Given a replay at 1×, when ten real seconds pass, then ten seconds of the match have. */
  it("runs in real time at 1×", () => {
    const clock = clockOf();
    run(10_000);
    expect(clock.current.time).toBe(10_000);
  });

  /** Given a machine that repaints twice a second only, when time passes, then the match keeps its pace. */
  it("does not slow down when ticks come late", () => {
    let now = 0;
    vi.spyOn(performance, "now").mockImplementation(() => now);
    const clock = clockOf();
    for (let tick = 0; tick < 4; tick += 1) {
      now += 500;
      run(50);
    }
    expect(clock.current.time).toBe(2_000);
  });

  /** Given a window put to sleep for an hour, when it wakes, then the match goes on from about where it was. */
  it("does not run through the match while the window sleeps", () => {
    let now = 0;
    vi.spyOn(performance, "now").mockImplementation(() => now);
    const clock = clockOf();
    now = 3_600_000;
    run(50);
    expect(clock.current.time).toBe(1_000);
    expect(clock.current.playing).toBe(true);
  });

  /** Given a running replay, when the speed is raised, then only the time after the change goes faster. */
  it("changes speed from the present instant", () => {
    const clock = clockOf();
    run(2_000);
    act(() => clock.current.setSpeed(16));
    run(1_000);
    expect(clock.current.time).toBe(18_000);
  });

  /** Given a pause, when real time passes and play is pressed, then the match resumes where it stopped. */
  it("holds still while paused and resumes there", () => {
    const clock = clockOf();
    run(3_000);
    act(() => clock.current.toggle());
    run(60_000);
    expect(clock.current).toMatchObject({ time: 3_000, playing: false });
    act(() => clock.current.toggle());
    run(1_000);
    expect(clock.current.time).toBe(4_000);
  });

  /** Given a running or paused replay, when it is moved, then it lands there, inside the match, and keeps its state. */
  it("seeks inside the recording without starting or stopping it", () => {
    const clock = clockOf();
    act(() => clock.current.seek(50_000));
    expect(clock.current).toMatchObject({ time: 50_000, playing: true });
    act(() => clock.current.toggle());
    act(() => clock.current.seek(-5));
    expect(clock.current).toMatchObject({ time: 0, playing: false });
    act(() => clock.current.seek(999_999));
    expect(clock.current.time).toBe(100_000);
  });

  /** Given a thumb held on the timeline, when time passes, then the replay waits under it, even at the very end, and runs on once let go. */
  it("waits while the timeline is dragged and runs on when it is let go", () => {
    const clock = clockOf();
    act(() => clock.current.hold());
    act(() => clock.current.seek(100_000));
    run(2_000);
    expect(clock.current).toMatchObject({ time: 100_000, playing: true });
    act(() => clock.current.seek(50_000));
    run(2_000);
    expect(clock.current.time).toBe(50_000);
    act(() => void window.dispatchEvent(new Event("pointerup")));
    run(1_000);
    expect(clock.current.time).toBe(51_000);
  });

  /** Given a move, when a second has passed, then what follows counts as having happened here again. */
  it("says it was moved for a second after a seek", () => {
    const clock = clockOf();
    expect(clock.current.moved).toBe(false);
    act(() => clock.current.seek(50_000));
    expect(clock.current.moved).toBe(true);
    run(1_000);
    expect(clock.current.moved).toBe(false);
  });

  /** Given the last second, when it passes, then the clock stops exactly at the end, and play starts again from the beginning. */
  it("stops at the end and plays again from the start", () => {
    const clock = clockOf(1_020);
    run(5_000);
    expect(clock.current).toMatchObject({ time: 1_020, playing: false });
    act(() => clock.current.toggle());
    expect(clock.current).toMatchObject({ time: 0, playing: true });
    run(500);
    expect(clock.current.time).toBe(500);
  });
});
