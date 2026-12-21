import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { SAVE_FLASH_MS, useSaveFlash } from "./useSaveFlash";

describe("useSaveFlash", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  /** Given a save is shown, when the two seconds pass, then it fades. */
  it("fades after the flash time", () => {
    const { result } = renderHook(() => useSaveFlash(1));
    act(() => result.current.showSaved());
    expect(result.current.saveFlash).toBe(true);
    act(() => vi.advanceTimersByTime(SAVE_FLASH_MS));
    expect(result.current.saveFlash).toBe(false);
  });

  /**
   * Given a first save shown a second ago and a second one arriving now
   * When the first save's two seconds would be over
   * Then the second is still showing: one timer, restarted, not two that cut each other short.
   */
  it("restarts the time for an overlapping save", () => {
    const { result } = renderHook(() => useSaveFlash(1));
    act(() => result.current.showSaved());
    act(() => vi.advanceTimersByTime(1000));
    act(() => result.current.showSaved());
    act(() => vi.advanceTimersByTime(1500));
    expect(result.current.saveFlash).toBe(true);
    act(() => vi.advanceTimersByTime(600));
    expect(result.current.saveFlash).toBe(false);
  });

  /** Given a save is shown, when the career on screen changes, then it is cleared at once. */
  it("clears on a career switch", () => {
    const { result, rerender } = renderHook(({ career }) => useSaveFlash(career), {
      initialProps: { career: 1 },
    });
    act(() => result.current.showSaved());
    rerender({ career: 2 });
    expect(result.current.saveFlash).toBe(false);
  });

  /** Given a save is shown, when the screen unmounts, then no timer is left to fire. */
  it("leaves no timer behind on unmount", () => {
    const { result, unmount } = renderHook(() => useSaveFlash(1));
    act(() => result.current.showSaved());
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });
});
