import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { TransfersTabController } from "./useTransfersTabController";
import { TransfersBudgetHeader } from "./TransfersTabHeader";

const state = {
  myTeam: { name: "Glasgow FC", transfer_budget: 546495 },
  t: (key: string) => key,
  transferWindowVariant: "success",
  transferWindowBadge: "Open",
  transferWindowSummary: "61 days left",
  nextTransferWindowLine: "Next window opens 1 January",
  agreedDealsRegistrationLine: null,
  weeklyWageBudget: 200255,
  myListedPlayers: [{}, {}, {}],
} as unknown as Pick<
  TransfersTabController,
  | "myTeam"
  | "t"
  | "transferWindowVariant"
  | "transferWindowBadge"
  | "transferWindowSummary"
  | "nextTransferWindowLine"
  | "agreedDealsRegistrationLine"
  | "weeklyWageBudget"
  | "myListedPlayers"
>;

describe("TransfersBudgetHeader", () => {
  /**
   * Given the club's budgets,
   * When the header is drawn,
   * Then the wage budget is always present (never hidden by a window-width breakpoint, which counts
   *      the sidebar the workspace does not have), and the card lays itself out by the width of its
   *      own container so the figures wrap beneath the text instead of leaving the window.
   */
  it("shows the budgets at every width and lays out by its container", () => {
    const { container } = render(<TransfersBudgetHeader state={state} />);

    const wage = screen.getByTestId("wage-budget-card");
    expect(wage).toBeVisible();
    for (let node: HTMLElement | null = wage; node; node = node.parentElement) {
      expect(node.className).not.toMatch(/(^|\s)hidden(\s|$)/);
    }
    expect(container.querySelector(".\\@container")).not.toBeNull();
    expect(wage.parentElement).toHaveClass("flex-wrap");
  });
});
