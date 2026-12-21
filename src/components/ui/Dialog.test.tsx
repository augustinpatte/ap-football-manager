import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";

import { Dialog, DialogCloseButton, DialogFooter } from "./Dialog";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

function Harness({
  onClose = vi.fn(),
  dismissOnBackdrop,
  busy,
}: {
  onClose?: () => void;
  dismissOnBackdrop?: boolean;
  busy?: boolean;
}) {
  const [open, setOpen] = useState(true);
  return (
    <>
      <button type="button">Opener</button>
      {open && (
        <Dialog
          labelledBy="t"
          onClose={() => {
            onClose();
            setOpen(false);
          }}
          dismissOnBackdrop={dismissOnBackdrop}
          busy={busy}
          className="p-4"
        >
          <h2 id="t">Title</h2>
          <button type="button">First</button>
          <button type="button">Last</button>
        </Dialog>
      )}
    </>
  );
}

describe("Dialog", () => {
  /**
   * Given a dialog is open
   * When assistive technology looks for it
   * Then it is a modal dialog named by its heading.
   */
  it("is a modal dialog named by its heading", () => {
    render(<Harness />);

    const dialog = screen.getByRole("dialog", { name: "Title" });
    expect(dialog).toHaveAttribute("aria-modal", "true");
  });

  /**
   * Given a dialog named by a plain label rather than a heading
   * When it opens
   * Then the label is its accessible name.
   */
  it("can be named by a label", () => {
    render(
      <Dialog label="Match details" onClose={() => {}}>
        <p>Body</p>
      </Dialog>,
    );

    expect(screen.getByRole("dialog", { name: "Match details" })).toBeInTheDocument();
  });

  /**
   * Given a dialog opens with no control asking for focus
   * When it mounts
   * Then focus moves into the dialog, off the button behind it.
   */
  it("takes focus on open", () => {
    render(<Harness />);

    expect(screen.getByRole("dialog")).toHaveFocus();
  });

  /**
   * Given a control inside the dialog focuses itself on mount
   * When the dialog opens
   * Then the dialog leaves that choice alone.
   */
  it("leaves focus where a child already put it", () => {
    render(
      <Dialog label="x" onClose={() => {}}>
        <input aria-label="Amount" autoFocus />
      </Dialog>,
    );

    expect(screen.getByLabelText("Amount")).toHaveFocus();
  });

  /**
   * Given the dialog was opened from a button that had focus
   * When it closes
   * Then focus returns to that button, even when a child had taken focus first.
   */
  it("returns focus to the opener, even past a child that took focus on mount", () => {
    function Opens() {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button type="button" onClick={() => setOpen(true)}>
            Opener
          </button>
          {open && (
            <Dialog label="x" onClose={() => setOpen(false)}>
              <input aria-label="Amount" autoFocus />
            </Dialog>
          )}
        </>
      );
    }
    render(<Opens />);
    const opener = screen.getByRole("button", { name: "Opener" });
    opener.focus();
    fireEvent.click(opener);
    expect(screen.getByLabelText("Amount")).toHaveFocus();

    fireEvent.keyDown(window, { key: "Escape" });

    expect(opener).toHaveFocus();
  });

  /**
   * Given an open dialog
   * When Escape is pressed
   * Then it asks to close.
   */
  it("asks to close on Escape", () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);

    fireEvent.keyDown(window, { key: "Escape" });

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  /**
   * Given a control inside the dialog already used Escape for itself
   * When that keydown reaches the window
   * Then the dialog stays.
   */
  it("ignores an Escape another control already handled", () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);
    const first = screen.getByRole("button", { name: "First" });
    first.addEventListener("keydown", (e) => e.preventDefault());

    fireEvent.keyDown(first, { key: "Escape" });

    expect(onClose).not.toHaveBeenCalled();
  });

  /**
   * Given focus is on the last control
   * When Tab is pressed
   * Then focus wraps to the first control instead of leaving the dialog.
   */
  it("keeps Tab inside the dialog", () => {
    render(<Harness />);
    screen.getByRole("button", { name: "Last" }).focus();

    fireEvent.keyDown(screen.getByRole("button", { name: "Last" }), { key: "Tab" });

    expect(screen.getByRole("button", { name: "First" })).toHaveFocus();
  });

  /**
   * Given a dialog that dismisses on backdrop click
   * When the backdrop is clicked, and when the panel is clicked
   * Then only the backdrop click closes it.
   */
  it("closes on a backdrop click but not a click inside", () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} dismissOnBackdrop />);

    fireEvent.click(screen.getByRole("heading", { name: "Title" }));
    expect(onClose).not.toHaveBeenCalled();

    fireEvent.mouseDown(screen.getByTestId("dialog-backdrop"));
    fireEvent.click(screen.getByTestId("dialog-backdrop"));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  /**
   * Given a press that starts inside the panel, as when selecting text in a field
   * When the pointer is released over the backdrop and the browser reports a click there
   * Then the dialog stays open and what was typed is not lost.
   */
  it("stays open when a press starts in the panel and ends on the backdrop", () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} dismissOnBackdrop />);

    // Browsers report that click on the common ancestor of the two targets: the layer around
    // the panel and the backdrop, not the backdrop itself.
    fireEvent.mouseDown(screen.getByRole("heading", { name: "Title" }));
    fireEvent.click(screen.getByTestId("dialog-layer"));

    expect(onClose).not.toHaveBeenCalled();
  });

  /**
   * Given the dialog has just opened with focus on the panel
   * When Shift+Tab is pressed
   * Then focus wraps to the last control instead of leaving for the page behind.
   */
  it("wraps Shift+Tab from the panel to the last control", () => {
    render(<Harness />);
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveFocus();

    const allowed = fireEvent.keyDown(dialog, { key: "Tab", shiftKey: true });

    expect(allowed).toBe(false);
    expect(screen.getByRole("button", { name: "Last" })).toHaveFocus();
  });

  /**
   * Given a dialog that does not dismiss on backdrop click
   * When the backdrop is clicked
   * Then it stays open.
   */
  it("ignores a backdrop click unless asked to dismiss on it", () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);

    fireEvent.mouseDown(screen.getByTestId("dialog-backdrop"));
    fireEvent.click(screen.getByTestId("dialog-backdrop"));

    expect(onClose).not.toHaveBeenCalled();
  });

  /**
   * Given work is in flight and the dialog refuses to close
   * When it is busy
   * Then aria-busy says so.
   */
  it("announces that it is busy", () => {
    render(<Harness busy />);

    expect(screen.getByRole("dialog")).toHaveAttribute("aria-busy", "true");
  });
});

describe("Dialog stack", () => {
  /**
   * Given two dialogs are open and the lower one's owner rerenders with a new onClose
   * When Escape is pressed
   * Then only the top dialog answers: a rerender must not move the lower one back to the top.
   */
  it("keeps top dialog keyboard authority when a lower one rerenders", () => {
    const lower = vi.fn();
    const top = vi.fn();
    const view = (closeLower: () => void) => (
      <>
        <Dialog label="Lower" onClose={closeLower}>
          <button type="button">Lower action</button>
        </Dialog>
        <Dialog label="Top" onClose={top}>
          <button type="button">Top action</button>
        </Dialog>
      </>
    );
    const { rerender } = render(view(lower));
    rerender(view(() => lower()));
    fireEvent.keyDown(screen.getByRole("dialog", { name: "Top" }), { key: "Escape" });
    expect(top).toHaveBeenCalledTimes(1);
    expect(lower).not.toHaveBeenCalled();
  });

  /**
   * Given a lower dialog whose callback changes on every render and a top dialog above it
   * When the lower one rerenders and Escape is pressed, then the top one closes
   * Then the lower one answers the next Escape with its newest callback, not a stale one.
   */
  it("calls the newest onClose of the dialog that is on top", () => {
    const stale = vi.fn();
    const fresh = vi.fn();
    const { rerender } = render(
      <Dialog label="Only" onClose={stale}>
        <button type="button">Action</button>
      </Dialog>,
    );
    rerender(
      <Dialog label="Only" onClose={fresh}>
        <button type="button">Action</button>
      </Dialog>,
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(fresh).toHaveBeenCalledTimes(1);
    expect(stale).not.toHaveBeenCalled();
  });

  /**
   * Given a top dialog that was busy and a lower dialog that rerenders as busy changes
   * When Tab and Shift+Tab are pressed in the top dialog after the busy -> idle transition
   * Then focus stays inside the top dialog.
   */
  it("keeps Tab and Shift+Tab in the top dialog across a busy -> idle rerender below", () => {
    const view = (busy: boolean) => (
      <>
        <Dialog label="Lower" busy={busy} onClose={() => (busy ? undefined : undefined)}>
          <button type="button">Lower action</button>
        </Dialog>
        <Dialog label="Top" onClose={() => {}}>
          <button type="button">Top first</button>
          <button type="button">Top last</button>
        </Dialog>
      </>
    );
    const { rerender } = render(view(true));
    rerender(view(false));
    const topFirst = screen.getByRole("button", { name: "Top first" });
    const topLast = screen.getByRole("button", { name: "Top last" });
    topLast.focus();
    fireEvent.keyDown(topLast, { key: "Tab" });
    expect(topFirst).toHaveFocus();
    fireEvent.keyDown(topFirst, { key: "Tab", shiftKey: true });
    expect(topLast).toHaveFocus();
  });

  /**
   * Given an upper dialog that cannot be dismissed over a lower one that can
   * When Escape is pressed
   * Then nothing closes: the lower dialog never answers for a dialog above it.
   */
  it("lets a non-dismissible top dialog swallow Escape", () => {
    const lower = vi.fn();
    render(
      <>
        <Dialog label="Lower" onClose={lower}>
          <button type="button">Lower action</button>
        </Dialog>
        <Dialog label="Top" onClose={() => {}} busy>
          <button type="button">Top action</button>
        </Dialog>
      </>,
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(lower).not.toHaveBeenCalled();
  });

  /**
   * Given an opener, a lower dialog opened from it and an upper dialog opened from the lower one
   * When the upper then the lower dialog close
   * Then focus returns to the lower dialog's control, then to the original opener.
   */
  it("returns focus to the correct opener after closing the upper then the lower dialog", () => {
    function Stack() {
      const [lowerOpen, setLowerOpen] = useState(false);
      const [upperOpen, setUpperOpen] = useState(false);
      return (
        <>
          <button type="button" onClick={() => setLowerOpen(true)}>
            Page opener
          </button>
          {lowerOpen && (
            <Dialog label="Lower" onClose={() => setLowerOpen(false)}>
              <button type="button" onClick={() => setUpperOpen(true)}>
                Lower opener
              </button>
              {upperOpen && (
                <Dialog label="Upper" onClose={() => setUpperOpen(false)}>
                  <button type="button">Upper action</button>
                </Dialog>
              )}
            </Dialog>
          )}
        </>
      );
    }
    render(<Stack />);
    const pageOpener = screen.getByRole("button", { name: "Page opener" });
    pageOpener.focus();
    fireEvent.click(pageOpener);
    const lowerOpener = screen.getByRole("button", { name: "Lower opener" });
    lowerOpener.focus();
    fireEvent.click(lowerOpener);
    expect(screen.getByRole("dialog", { name: "Upper" })).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "Upper" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Lower opener" })).toHaveFocus();

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(pageOpener).toHaveFocus();
  });

  /**
   * Given a dialog is open over a page and over another dialog
   * When the top dialog is open
   * Then everything behind it is inert (keyboard and assistive technology cannot reach it, which
   *      `aria-modal` alone does not guarantee), and it becomes live again as dialogs close.
   */
  it("makes everything behind the top dialog inert and restores it on close", () => {
    function Stack() {
      const [upperOpen, setUpperOpen] = useState(true);
      return (
        <>
          <main data-testid="page">
            <button type="button">Page action</button>
          </main>
          <Dialog label="Lower" onClose={() => {}}>
            <button type="button">Lower action</button>
          </Dialog>
          {upperOpen && (
            <Dialog label="Upper" onClose={() => setUpperOpen(false)}>
              <button type="button">Upper action</button>
            </Dialog>
          )}
        </>
      );
    }
    render(<Stack />);
    const lowerLayer = screen.getByRole("dialog", { name: "Lower" }).parentElement;
    const upperLayer = screen.getByRole("dialog", { name: "Upper" }).parentElement;
    expect(screen.getByTestId("page")).toHaveAttribute("inert");
    expect(lowerLayer).toHaveAttribute("inert");
    expect(upperLayer).not.toHaveAttribute("inert");

    fireEvent.keyDown(window, { key: "Escape" });

    expect(screen.getByTestId("page")).toHaveAttribute("inert");
    expect(lowerLayer).not.toHaveAttribute("inert");
  });

  /**
   * Given the last dialog closes
   * When the page is shown again
   * Then nothing that the dialogs made inert stays inert, and an element that was inert for its
   *      own reasons stays inert.
   */
  it("leaves the page live again once no dialog is open, and keeps foreign inert as it was", () => {
    function Stack() {
      const [open, setOpen] = useState(true);
      return (
        <>
          <main data-testid="page">
            <button type="button">Page action</button>
          </main>
          <aside data-testid="foreign" inert>
            <button type="button">Foreign</button>
          </aside>
          {open && (
            <Dialog label="Only" onClose={() => setOpen(false)}>
              <button type="button">Action</button>
            </Dialog>
          )}
        </>
      );
    }
    render(<Stack />);
    expect(screen.getByTestId("page")).toHaveAttribute("inert");

    fireEvent.keyDown(window, { key: "Escape" });

    expect(screen.getByTestId("page")).not.toHaveAttribute("inert");
    expect(screen.getByTestId("foreign")).toHaveAttribute("inert");
  });
});

describe("DialogCloseButton", () => {
  /**
   * Given the shared close button
   * When it is activated
   * Then it asks to close, under an accessible name.
   */
  it("is named and asks to close", () => {
    const onClose = vi.fn();
    render(<DialogCloseButton onClose={onClose} />);

    fireEvent.click(screen.getByRole("button", { name: "common.close" }));

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  /**
   * Given closing is refused
   * When the button is disabled
   * Then it cannot be activated.
   */
  it("can be disabled", () => {
    render(<DialogCloseButton onClose={() => {}} disabled />);

    expect(screen.getByRole("button", { name: "common.close" })).toBeDisabled();
  });
});

describe("Dialog height", () => {
  /**
   * Given a dialog whose content is taller than the window
   * When it opens
   * Then the panel is bound to the window and scrolls inside itself, so no control is pushed
   *      below the screen. (A browser lays this out; jsdom only shows the contract is declared.
   *      The real measurement is in the UX1 report.)
   */
  it("is bound to the window and scrolls inside itself", () => {
    render(
      <Dialog label="Tall" onClose={vi.fn()} className="p-4">
        <p>Body</p>
      </Dialog>,
    );

    const panel = screen.getByRole("dialog");
    expect(panel.className).toContain("max-h-full");
    expect(panel.className).toContain("overflow-y-auto");
    expect(panel.className).toContain("overscroll-contain");
  });

  /**
   * Given a dialog with an action row
   * When the row is a DialogFooter
   * Then it sticks to the bottom of the scrolling panel so Submit and Close stay reachable.
   */
  it("keeps a DialogFooter pinned to the bottom of the panel", () => {
    render(
      <Dialog label="Tall" onClose={vi.fn()} className="p-6">
        <DialogFooter>
          <button type="button">Submit</button>
        </DialogFooter>
      </Dialog>,
    );

    const footer = screen.getByRole("button", { name: "Submit" }).parentElement;
    expect(footer?.className).toContain("sticky");
    expect(footer?.className).toContain("bottom-0");
  });
});
