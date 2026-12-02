import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { RefreshFailedNotice } from "./RefreshFailedNotice";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

describe("RefreshFailedNotice", () => {
  /**
   * Given a screen that kept its last data after a failed refresh
   * When the notice is shown
   * Then it is announced as an alert and says the data may be out of date.
   */
  it("announces that the information shown may be out of date", () => {
    render(<RefreshFailedNotice onRetry={() => {}} />);

    const notice = screen.getByRole("alert");
    expect(notice).toHaveTextContent("errors.refreshFailedTitle");
    expect(notice).toHaveTextContent("errors.refreshFailedBody");
  });

  /**
   * Given the notice with a retry handler
   * When the player presses the retry button
   * Then the handler runs once.
   */
  it("asks again when the player presses retry", () => {
    const onRetry = vi.fn();
    render(<RefreshFailedNotice onRetry={onRetry} />);

    fireEvent.click(screen.getByRole("button", { name: "errors.refreshFailedRetry" }));

    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  /**
   * Given a failure the game has no text for
   * When the notice is shown with its reference
   * Then the reference is quoted; without one, no reference line appears.
   */
  it("quotes the reference of an unrecognised failure only when there is one", () => {
    const { rerender } = render(<RefreshFailedNotice onRetry={() => {}} reference="ABC123" />);
    expect(screen.getByRole("alert")).toHaveTextContent("errors.refreshFailedReference");

    rerender(<RefreshFailedNotice onRetry={() => {}} />);
    expect(screen.getByRole("alert")).not.toHaveTextContent("errors.refreshFailedReference");
  });
});
