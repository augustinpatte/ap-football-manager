import { act, renderHook, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { useFetchedSquad } from "./useFetchedSquad";
import { useRefreshFailure } from "./useRefreshFailure";
import { useSquadFitness } from "./useSquadFitness";
import { useTrainingFocusAttributes } from "./useTrainingFocusAttributes";
import { useTrainingOutlook } from "./useTrainingOutlook";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

/** Each read hook reports a failed read to the screen and asks again when the player retries. */
describe("read hooks and the refresh notice", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.spyOn(console, "error").mockImplementation(() => {});
  });

  const readers: [string, (refresh: ReturnType<typeof useRefreshFailure>) => unknown][] = [
    ["the squad", (refresh) => useFetchedSquad("team-1", "2026-08-01", undefined, refresh)],
    ["the squad fitness", (refresh) => useSquadFitness(undefined, refresh)],
    ["the training outlook", (refresh) => useTrainingOutlook(undefined, refresh)],
    ["the training focus attributes", (refresh) => useTrainingFocusAttributes(refresh)],
  ];

  for (const [name, read] of readers) {
    /**
     * Given a screen that reads ${name} and a backend that cannot answer
     * When the read fails and then the player retries against a backend that answers
     * Then the screen is failed after the first read, asks again on retry, and is clear after.
     */
    it(`reports a failed read of ${name} and asks again on retry`, async () => {
      vi.mocked(invoke).mockRejectedValueOnce(new Error("offline"));
      vi.mocked(invoke).mockResolvedValue([]);
      const { result } = renderHook(() => {
        const refresh = useRefreshFailure();
        read(refresh);
        return refresh;
      });

      await waitFor(() => expect(result.current.failed).toBe(true));
      act(() => result.current.retry());

      await waitFor(() => expect(result.current.failed).toBe(false));
      expect(vi.mocked(invoke).mock.calls.length).toBeGreaterThanOrEqual(2);
    });
  }
});
