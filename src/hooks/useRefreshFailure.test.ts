import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { useRefreshFailure } from "./useRefreshFailure";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

describe("useRefreshFailure", () => {
  beforeEach(() => {
    vi.spyOn(console, "error").mockImplementation(() => {});
  });
  afterEach(() => {
    vi.restoreAllMocks();
  });

  /**
   * Given a screen with no failed read
   * When it starts
   * Then it is not failed and has made no retry.
   */
  it("starts with nothing failed", () => {
    const { result } = renderHook(() => useRefreshFailure());

    expect(result.current.failed).toBe(false);
    expect(result.current.attempt).toBe(0);
  });

  /**
   * Given two reads of one screen, both failed
   * When one of them succeeds on a later attempt
   * Then the screen is still failed until the other succeeds too.
   */
  it("stays failed while any one read has not recovered", () => {
    const { result } = renderHook(() => useRefreshFailure());

    act(() => {
      result.current.reportFailure("outlook", new Error("boom"));
      result.current.reportFailure("fitness", new Error("boom"));
    });
    act(() => result.current.reportSuccess("outlook"));
    expect(result.current.failed).toBe(true);

    act(() => result.current.reportSuccess("fitness"));
    expect(result.current.failed).toBe(false);
  });

  /**
   * Given a failed read
   * When the player retries
   * Then the attempt counter advances so every reading effect asks again.
   */
  it("advances the attempt counter on retry", () => {
    const { result } = renderHook(() => useRefreshFailure());

    act(() => result.current.reportFailure("squad", new Error("boom")));
    act(() => result.current.retry());

    expect(result.current.attempt).toBe(1);
  });

  /**
   * Given a failure the game has no text for
   * When it is reported
   * Then a reference is available to quote; a known refusal has none.
   */
  it("keeps a reference only for an unrecognised failure", () => {
    const { result } = renderHook(() => useRefreshFailure());

    act(() => result.current.reportFailure("squad", new Error("boom")));
    expect(result.current.reference).toMatch(/\S/);

    act(() => result.current.reportSuccess("squad"));
    expect(result.current.reference).toBeNull();
  });
});
