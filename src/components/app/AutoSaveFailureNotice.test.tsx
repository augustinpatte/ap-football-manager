import { act, render, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import i18n, { i18nReady } from "../../i18n";
import AutoSaveFailureNotice from "./AutoSaveFailureNotice";

const showErrorMock = vi.fn(async () => undefined);
let announce: ((reasonKey: string) => void) | null = null;

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("../../lib/errorDialog", () => ({
  showError: (...args: unknown[]) => showErrorMock(...(args as [])),
}));
vi.mock("../../services/sessionService", () => ({
  onAutoSaveFailed: async (handler: (reasonKey: string) => void) => {
    announce = handler;
    return () => {
      announce = null;
    };
  },
}));

describe("AutoSaveFailureNotice", () => {
  beforeEach(async () => {
    await i18nReady;
    await i18n.changeLanguage("en");
    showErrorMock.mockClear();
    announce = null;
  });

  /**
   * Given Auto-Save is on and the backend could not write the career after a day
   * When it announces the failure with a translation key
   * Then the player is told, in their language, that the day is only in memory and why.
   */
  it("reports a failed automatic save with the reason", async () => {
    render(<AutoSaveFailureNotice />);
    await waitFor(() => expect(announce).not.toBeNull());

    await act(async () => announce?.("be.error.gamePersistence.writeFailed"));

    expect(showErrorMock).toHaveBeenCalledTimes(1);
    const [title, detail] = showErrorMock.mock.calls[0] as unknown as [string, string];
    expect(title).toBe(i18n.t("autoSaveFailure.title"));
    expect(detail).toContain(i18n.t("be.error.gamePersistence.writeFailed"));
    expect(detail).not.toContain("be.error.");
    expect(detail).not.toContain("{{");
  });

  /** Given the notice is unmounted, then it stops listening. */
  it("stops listening when it goes away", async () => {
    const view = render(<AutoSaveFailureNotice />);
    await waitFor(() => expect(announce).not.toBeNull());
    view.unmount();
    await waitFor(() => expect(announce).toBeNull());
  });
});
