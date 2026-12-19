import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";

import DashboardExitConfirmModal from "./DashboardExitConfirmModal";
import DashboardExitSavingModal from "./DashboardExitSavingModal";
import DashboardMatchConfirmModal from "./DashboardMatchConfirmModal";
import DashboardSimulatingModal from "./DashboardSimulatingModal";

vi.mock("react-i18next", async (importOriginal) => ({
  ...(await importOriginal<typeof import("react-i18next")>()),
  useTranslation: () => ({ t: (key: string) => key }),
}));

// jsdom has no layout: the feed scrolls itself into view.
Element.prototype.scrollIntoView = vi.fn();

const modeMeta = { desc: "desc", icon: null, label: "Full match control" };

function MatchConfirmWithOpener({
  onCancel,
  onConfirm,
}: {
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        go-to-the-field
      </button>
      {open ? (
        <DashboardMatchConfirmModal
          matchMode="live"
          modeMeta={modeMeta}
          onCancel={() => {
            onCancel();
            setOpen(false);
          }}
          onConfirm={onConfirm}
          teams={[]}
          todayMatchFixture={null}
        />
      ) : null}
    </>
  );
}

describe("the match-day confirmation dialog", () => {
  it("Given it is open, Then it is a named modal dialog and focus is inside it", () => {
    render(
      <DashboardMatchConfirmModal
        matchMode="live"
        modeMeta={modeMeta}
        onCancel={vi.fn()}
        onConfirm={vi.fn()}
        teams={[]}
        todayMatchFixture={null}
      />,
    );
    const dialog = screen.getByRole("dialog", { name: "continueMenu.matchDayTitle" });
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(dialog.contains(document.activeElement)).toBe(true);
  });

  it("Given Tab is pressed past the last control, Then focus cycles inside the dialog, in both directions", () => {
    render(
      <DashboardMatchConfirmModal
        matchMode="live"
        modeMeta={modeMeta}
        onCancel={vi.fn()}
        onConfirm={vi.fn()}
        teams={[]}
        todayMatchFixture={null}
      />,
    );
    const cancel = screen.getByRole("button", { name: "common.cancel" });
    const confirm = screen.getByRole("button", { name: "common.confirm" });
    confirm.focus();
    fireEvent.keyDown(window, { key: "Tab" });
    expect(cancel).toHaveFocus();
    fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
    expect(confirm).toHaveFocus();
  });

  it("Given Escape, Then it cancels (a safe cancellation) and nothing is confirmed", () => {
    const onCancel = vi.fn();
    const onConfirm = vi.fn();
    render(
      <DashboardMatchConfirmModal
        matchMode="live"
        modeMeta={modeMeta}
        onCancel={onCancel}
        onConfirm={onConfirm}
        teams={[]}
        todayMatchFixture={null}
      />,
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("Given it is cancelled and reopened, Then focus returns to the button that opened it, and a confirmation is delivered once", () => {
    const onCancel = vi.fn();
    const onConfirm = vi.fn();
    render(<MatchConfirmWithOpener onCancel={onCancel} onConfirm={onConfirm} />);
    const opener = screen.getByRole("button", { name: "go-to-the-field" });
    opener.focus();
    fireEvent.click(opener);
    fireEvent.click(screen.getByRole("button", { name: "common.cancel" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
    expect(onConfirm).not.toHaveBeenCalled();

    fireEvent.click(opener);
    fireEvent.click(screen.getByRole("button", { name: "common.confirm" }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });
});

describe("the save and discard dialogs", () => {
  it("Given the exit confirmation, Then Escape cancels it and it is a modal dialog", () => {
    const onCancel = vi.fn();
    render(<DashboardExitConfirmModal onCancel={onCancel} onConfirm={vi.fn()} />);
    expect(screen.getByRole("dialog", { name: "exitConfirm.title" })).toHaveAttribute(
      "aria-modal",
      "true",
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("Given a save in flight, Then the dialog is busy and offers no way out", () => {
    render(<DashboardExitSavingModal />);
    const dialog = screen.getByRole("dialog", { name: "exitConfirm.savingTitle" });
    expect(dialog).toHaveAttribute("aria-busy", "true");
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });
});

describe("the simulation progress dialog", () => {
  it("Given a plain advance in progress, Then it is busy and Escape does not dismiss it", () => {
    render(<DashboardSimulatingModal />);
    const dialog = screen.getByRole("dialog", { name: "dashboard.simulating" });
    expect(dialog).toHaveAttribute("aria-busy", "true");
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("Given a digest still running, Then Escape does not close it; once finished, Escape dismisses it", () => {
    const onDismiss = vi.fn();
    const { rerender } = render(
      <DashboardSimulatingModal digestEntries={[]} isDigestRunning onDismiss={onDismiss} />,
    );
    expect(screen.getByRole("dialog", { name: "dashboard.digestAdvancing" })).toHaveAttribute(
      "aria-busy",
      "true",
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onDismiss).not.toHaveBeenCalled();

    rerender(
      <DashboardSimulatingModal digestEntries={[]} isDigestRunning={false} onDismiss={onDismiss} />,
    );
    expect(screen.getByRole("dialog", { name: "dashboard.digestDone" })).not.toHaveAttribute(
      "aria-busy",
      "true",
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });
});

describe("two dialogs open at once", () => {
  it("Given the exit confirmation under another dialog, Then only the top one answers Tab and Escape", () => {
    const lowerEscape = vi.fn();
    const upperEscape = vi.fn();
    render(
      <>
        <DashboardExitConfirmModal onCancel={lowerEscape} onConfirm={vi.fn()} />
        <DashboardMatchConfirmModal
          matchMode="live"
          modeMeta={modeMeta}
          onCancel={upperEscape}
          onConfirm={vi.fn()}
          teams={[]}
          todayMatchFixture={null}
        />
      </>,
    );
    const confirm = screen.getByRole("button", { name: "common.confirm" });
    confirm.focus();
    fireEvent.keyDown(window, { key: "Tab" });
    expect(screen.getByRole("button", { name: "common.cancel" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(upperEscape).toHaveBeenCalledTimes(1);
    expect(lowerEscape).not.toHaveBeenCalled();
  });

  it("Given a busy dialog with nothing to press, Then Tab keeps focus on it", () => {
    render(<DashboardExitSavingModal />);
    const dialog = screen.getByRole("dialog");
    fireEvent.keyDown(window, { key: "Tab" });
    expect(dialog).toHaveFocus();
  });
});
