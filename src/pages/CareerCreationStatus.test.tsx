import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CareerCreationStatus } from "./CareerCreationStatus";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, number>) =>
      params ? `${key}:${params.seconds}` : key,
  }),
}));

describe("CareerCreationStatus", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  /**
   * Given a career being built
   * When the status is shown
   * Then it says what is happening and that it can take a while, in a status region.
   */
  it("says what the game is doing and that it can take a while", () => {
    render(<CareerCreationStatus />);

    const status = screen.getByRole("status");
    expect(status).toHaveTextContent("teamSelect.preparingTitle");
    expect(status).toHaveTextContent("teamSelect.preparingBody");
  });

  /**
   * Given the status has been shown for 65 real seconds
   * When time passes
   * Then the elapsed time it reports is the time that passed, and it claims no percentage.
   */
  it("reports the time that really passed and no progress it cannot know", () => {
    render(<CareerCreationStatus />);

    act(() => {
      vi.advanceTimersByTime(65_000);
    });

    expect(screen.getByText("teamSelect.preparingElapsed:65")).toBeInTheDocument();
    expect(screen.queryByText(/%/)).not.toBeInTheDocument();
  });
});
