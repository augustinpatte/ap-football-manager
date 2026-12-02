import { act, render } from "@testing-library/react";
import { useRef } from "react";
import { describe, expect, it } from "vitest";

import { useWorkspaceScroll } from "./useWorkspaceScroll";

function Workspace({ tab, profileOpen }: { tab: string; profileOpen: boolean }) {
  const scroller = useRef<HTMLDivElement>(null);
  const { onScroll } = useWorkspaceScroll(scroller, tab, profileOpen);
  return <div ref={scroller} data-testid="workspace" onScroll={onScroll} />;
}

function scrollTo(element: HTMLElement, top: number) {
  act(() => {
    element.scrollTop = top;
    element.dispatchEvent(new Event("scroll", { bubbles: true }));
  });
}

describe("useWorkspaceScroll", () => {
  /**
   * Given a manager who scrolled a long list down and opened a player's profile
   * When they go back to the list
   * Then the list is where they left it, and the profile itself opened at its top.
   */
  it("returns to where the list was after a profile, and opens the profile at its top", () => {
    const { getByTestId, rerender } = render(<Workspace tab="Squad" profileOpen={false} />);
    const workspace = getByTestId("workspace");
    scrollTo(workspace, 640);

    rerender(<Workspace tab="Squad" profileOpen />);
    expect(workspace.scrollTop).toBe(0);
    scrollTo(workspace, 120); // reading the profile

    rerender(<Workspace tab="Squad" profileOpen={false} />);
    expect(workspace.scrollTop).toBe(640);
  });

  /**
   * Given a profile opened from one tab
   * When the manager leaves it for a different tab
   * Then that tab opens at its top: the old tab's position is not carried across.
   */
  it("does not carry a tab's position to another tab", () => {
    const { getByTestId, rerender } = render(<Workspace tab="Squad" profileOpen={false} />);
    const workspace = getByTestId("workspace");
    scrollTo(workspace, 500);
    rerender(<Workspace tab="Squad" profileOpen />);

    rerender(<Workspace tab="Finances" profileOpen={false} />);
    expect(workspace.scrollTop).toBe(0);
  });
});
