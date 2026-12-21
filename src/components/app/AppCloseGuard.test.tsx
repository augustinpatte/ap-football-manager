import { useState } from "react";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n, { i18nReady } from "../../i18n";
import DashboardMatchConfirmModal from "../dashboard/DashboardMatchConfirmModal";
import AppCloseGuard from "./AppCloseGuard";

const closeSessionMock = vi.fn();
let announce: (() => void) | null = null;
const destroyMock = vi.fn(async () => undefined);

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ destroy: destroyMock }) }));
vi.mock("../../services/sessionService", () => ({
  closeSession: (...args: unknown[]) => closeSessionMock(...args),
  onCloseDecisionNeeded: async (handler: () => void) => {
    announce = handler;
    return () => {
      announce = null;
    };
  },
}));

const saveQuit = () => i18n.t("closeConfirm.saveQuit");
const quitWithoutSaving = () => i18n.t("closeConfirm.quitNoSave");

async function askedToClose() {
  render(<AppCloseGuard />);
  await waitFor(() => expect(announce).not.toBeNull());
  await act(async () => announce?.());
}

describe("AppCloseGuard", () => {
  beforeEach(async () => {
    await i18nReady;
    await i18n.changeLanguage("en");
    closeSessionMock.mockReset();
    destroyMock.mockClear();
    announce = null;
  });

  /** Given the backend has not asked anything, when the app is idle, then no dialog is shown. */
  it("shows nothing until the backend says the file is behind", async () => {
    render(<AppCloseGuard />);
    await waitFor(() => expect(announce).not.toBeNull());
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  /**
   * Given the backend reports a close over unsaved state,
   * When the dialog opens and Escape is pressed,
   * Then it is a named dialog that holds focus and Escape means Cancel: nothing is saved, discarded
   *      or closed, so a keyboard user never quits by accident.
   */
  it("asks in a named dialog that Escape cancels without closing anything", async () => {
    await askedToClose();
    const dialog = screen.getByRole("dialog", { name: i18n.t("closeConfirm.title") });
    expect(dialog).toContainElement(document.activeElement as HTMLElement);

    fireEvent.keyDown(dialog, { key: "Escape" });

    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(closeSessionMock).not.toHaveBeenCalled();
    expect(destroyMock).not.toHaveBeenCalled();
  });

  /**
   * Given the dialog is open,
   * When the player chooses Save & Quit and the backend is still saving,
   * Then the window is not destroyed until the backend says the career is closed.
   */
  it("destroys the window only after the backend has closed the career", async () => {
    await askedToClose();
    let finish: (outcome: string) => void = () => {};
    closeSessionMock.mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));

    fireEvent.click(screen.getByRole("button", { name: saveQuit() }));

    expect(closeSessionMock).toHaveBeenCalledWith("save");
    expect(destroyMock).not.toHaveBeenCalled();
    await act(async () => finish("closed"));
    await waitFor(() => expect(destroyMock).toHaveBeenCalledOnce());
  });

  /**
   * Given a Save & Quit that is still running,
   * When Escape is pressed,
   * Then the dialog stays: Escape is Cancel, and a cancel that did not cancel would leave the quit
   *      carrying on with nothing on screen to report its failure. The player is told it is working.
   */
  it("ignores Escape while an attempt is running and says it is working", async () => {
    await askedToClose();
    closeSessionMock.mockReturnValue(new Promise(() => {}));
    fireEvent.click(screen.getByRole("button", { name: saveQuit() }));

    const dialog = screen.getByRole("dialog", { name: i18n.t("closeConfirm.title") });
    fireEvent.keyDown(dialog, { key: "Escape" });

    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent(i18n.t("closeConfirm.working"));
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
  });

  /**
   * Given a Save & Quit that is running and then ends without closing (the save is refused),
   * Then focus is back on a choice inside the dialog, not lost to the page behind it.
   */
  it("puts focus back on a choice when an attempt ends without closing", async () => {
    await askedToClose();
    let refuse: (reason: string) => void = () => {};
    closeSessionMock.mockReturnValueOnce(new Promise((_, reject) => (refuse = reject)));
    fireEvent.click(screen.getByRole("button", { name: saveQuit() }));
    await waitFor(() =>
      expect(screen.getByRole("status")).toHaveTextContent(i18n.t("closeConfirm.working")),
    );

    await act(async () => refuse("be.error.saveSupersededByLaterChange"));

    const dialog = screen.getByRole("dialog");
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("button", { name: saveQuit() })),
    );
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
  });

  /** Given Save & Quit is already running, when it is clicked again, then the backend is asked once. */
  it("ignores a second choice while one is running", async () => {
    await askedToClose();
    closeSessionMock.mockReturnValue(new Promise(() => {}));

    fireEvent.click(screen.getByRole("button", { name: saveQuit() }));
    fireEvent.click(screen.getByRole("button", { name: quitWithoutSaving() }));

    expect(closeSessionMock).toHaveBeenCalledTimes(1);
  });

  /** Given an explicit Quit Without Saving, then the backend is asked to discard (never to save). */
  it("discards only when the player chooses to", async () => {
    await askedToClose();
    closeSessionMock.mockResolvedValueOnce("closed");

    fireEvent.click(screen.getByRole("button", { name: quitWithoutSaving() }));

    await waitFor(() => expect(destroyMock).toHaveBeenCalledOnce());
    expect(closeSessionMock).toHaveBeenCalledWith("discard");
    expect(closeSessionMock).not.toHaveBeenCalledWith("save");
  });

  /**
   * Given the backend refuses a save with a translation key,
   * When Save & Quit is chosen,
   * Then the translated reason is shown, the window stays, and the player can try again.
   */
  it("keeps the window and says why when the save is refused", async () => {
    await askedToClose();
    closeSessionMock.mockRejectedValueOnce("be.error.saveSupersededByLaterChange");

    fireEvent.click(screen.getByRole("button", { name: saveQuit() }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(i18n.t("be.error.saveSupersededByLaterChange"));
    expect(alert).not.toHaveTextContent("be.error.");
    expect(destroyMock).not.toHaveBeenCalled();
    closeSessionMock.mockResolvedValueOnce("closed");
    fireEvent.click(screen.getByRole("button", { name: saveQuit() }));
    await waitFor(() => expect(destroyMock).toHaveBeenCalledOnce());
  });

  /** Given a failure with no sentence of its own, then the generic reassurance is shown, not the raw error. */
  it("explains an unknown failure without leaking it", async () => {
    await askedToClose();
    closeSessionMock.mockRejectedValueOnce(new Error("disk unavailable"));

    fireEvent.click(screen.getByRole("button", { name: saveQuit() }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(i18n.t("closeConfirm.failed"));
    expect(alert).not.toHaveTextContent("disk unavailable");
    expect(destroyMock).not.toHaveBeenCalled();
  });

  /**
   * Given the file fell behind again while the player chose,
   * When the backend answers needsDecision,
   * Then the window is not destroyed and the choice is offered again.
   */
  it("does not close when the backend says a decision is still needed", async () => {
    await askedToClose();
    closeSessionMock.mockResolvedValueOnce("needsDecision");

    fireEvent.click(screen.getByRole("button", { name: saveQuit() }));

    await waitFor(() => expect(closeSessionMock).toHaveBeenCalledOnce());
    expect(destroyMock).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: saveQuit() })).toBeEnabled();
  });
});

describe("AppCloseGuard over a match-day confirmation", () => {
  beforeEach(async () => {
    await i18nReady;
    await i18n.changeLanguage("en");
    closeSessionMock.mockReset();
    destroyMock.mockClear();
    announce = null;
  });

  /**
   * Given the match-day confirmation is waiting for an answer (the day has not been played) and the
   *      page rerenders with a new cancel callback, as the dashboard does on every tick
   * When the window is asked to close and the player presses Escape
   * Then only the close guard is cancelled: the career is not closed or saved, the day is not
   *      played, and the match is still awaiting confirmation.
   */
  it("Escape cancels only the close guard and leaves the match awaiting confirmation", async () => {
    const played = vi.fn();
    const cancelledMatch = vi.fn();
    let tick: () => void = () => {};
    function Page() {
      const [, setTicks] = useState(0);
      tick = () => setTicks((n) => n + 1);
      return (
        <>
          <AppCloseGuard />
          <DashboardMatchConfirmModal
            matchMode="live"
            modeMeta={{ desc: "d", icon: null, label: "Classic" }}
            onCancel={() => cancelledMatch()}
            onConfirm={() => played()}
            teams={[]}
            todayMatchFixture={null}
          />
        </>
      );
    }
    render(<Page />);
    await waitFor(() => expect(announce).not.toBeNull());
    await act(async () => announce?.());
    const closeDialog = screen.getByRole("dialog", { name: i18n.t("closeConfirm.title") });
    act(() => tick());

    fireEvent.keyDown(closeDialog, { key: "Escape" });

    await waitFor(() =>
      expect(
        screen.queryByRole("dialog", { name: i18n.t("closeConfirm.title") }),
      ).not.toBeInTheDocument(),
    );
    expect(
      screen.getByRole("dialog", { name: i18n.t("continueMenu.matchDayTitle") }),
    ).toBeInTheDocument();
    expect(cancelledMatch).not.toHaveBeenCalled();
    expect(played).not.toHaveBeenCalled();
    expect(closeSessionMock).not.toHaveBeenCalled();
    expect(destroyMock).not.toHaveBeenCalled();
  });
});
