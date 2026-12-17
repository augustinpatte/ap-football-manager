import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { RecruitmentStatus } from "../../services/squadManagementService";
import RecruitmentStatusCard from "./RecruitmentStatusCard";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, unknown>) =>
      params ? `${key} ${Object.values(params).join(" ")}` : key,
    i18n: { language: "en" },
  }),
}));

const status = (overrides: Partial<RecruitmentStatus> = {}): RecruitmentStatus => ({
  buying: "ambitious",
  selling: "veryFirm",
  phase: "waitingForPlace",
  approvalsWaiting: 0,
  offersWaiting: 0,
  delegated: true,
  asksFirst: false,
  preferredSize: 25,
  plannedSize: 19,
  usablePlaces: 0,
  transferMoney: 1_000_000,
  wageRoom: 5_000,
  groups: [{ group: "Forward", have: 2, want: 6, urgent: true }],
  priorities: [{ group: "Forward", kind: "urgent" }],
  talks: [{ playerId: "p", playerName: "Target", group: "Forward" }],
  blockers: ["noPlace"],
  windowOpensOn: null,
  lastSearch: {
    date: "2026-08-01",
    weighed: 12,
    overpriced: 5,
    unaffordable: 4,
    unwilling: 2,
    not_possible: 1,
    not_worth_it: 0,
    no_better_player: 0,
    looked_for_upgrades: false,
    upgrade_waits_for_place: false,
    exchange_blocker: "",
  },
  exchange: null,
  ...overrides,
});

describe("RecruitmentStatusCard", () => {
  // Braces, so that the mock is not handed back to vitest as a cleanup to call.
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it("shows progress to the preferred size, priorities, talks, blockers and the last search", async () => {
    vi.mocked(invoke).mockResolvedValue(status());
    render(<RecruitmentStatusCard refreshKey={0} />);

    expect(await screen.findByText("recruitment.progress 19 25")).toBeInTheDocument();
    expect(screen.getByText("recruitment.group common.positions.Forward 2 6")).toBeInTheDocument();
    expect(screen.getByText("recruitment.urgent")).toBeInTheDocument();
    expect(screen.getByText("Target")).toBeInTheDocument();
    expect(screen.getByText(/^recruitment\.blocker\.noPlace/)).toBeInTheDocument();
    expect(screen.getByText(/recruitment\.lastSearch .* 12 5 4 2 1/)).toBeInTheDocument();
  });

  /**
   * Given an ambitious buyer who searched for a better player and found nobody
   * Then the card shows the policy in force, says the search found nobody better (which is not a
   *      healthy squad), and counts the upgrades turned down.
   */
  it("tells an ambitious search that found nobody from a healthy squad", async () => {
    vi.mocked(invoke).mockResolvedValue(
      status({
        phase: "noBetterPlayer",
        blockers: [],
        priorities: [{ group: "Forward", kind: "upgrade" }],
        lastSearch: {
          date: "2026-08-01",
          weighed: 0,
          overpriced: 0,
          unaffordable: 0,
          unwilling: 0,
          not_possible: 0,
          not_worth_it: 3,
          no_better_player: 41,
          looked_for_upgrades: true,
          upgrade_waits_for_place: false,
          exchange_blocker: "",
        },
      }),
    );
    render(<RecruitmentStatusCard refreshKey={0} />);

    expect(await screen.findByText("recruitment.phase.noBetterPlayer")).toBeInTheDocument();
    expect(
      screen.getByText(
        "recruitment.policy staff.delegation.policy.buyingStance.ambitious staff.delegation.policy.sellingStance.veryFirm",
      ),
    ).toBeInTheDocument();
    expect(screen.getByText("recruitment.lastSearchUpgrades 41 3")).toBeInTheDocument();
  });

  /**
   * Given deals waiting for the manager's answer
   * Then the card says how many, so a signing that waits on him is not mistaken for inactivity.
   */
  it("says how many signings and offers wait for the manager", async () => {
    vi.mocked(invoke).mockResolvedValue(
      status({ phase: "awaitingApproval", approvalsWaiting: 2, offersWaiting: 1 }),
    );
    render(<RecruitmentStatusCard refreshKey={0} />);

    expect(await screen.findByText("recruitment.phase.awaitingApproval")).toBeInTheDocument();
    expect(screen.getByText("recruitment.approvals 2 1")).toBeInTheDocument();
  });

  /**
   * Given a signing waiting for the manager's yes and a card shown away from the proposals
   * When the manager presses the route
   * Then he is taken to where they are answered; with nothing waiting there is no route, and the
   * card never changes authority or ceilings itself.
   */
  it("offers a way to the waiting proposals only when some wait", async () => {
    const open = vi.fn();
    vi.mocked(invoke).mockResolvedValue(status({ phase: "awaitingApproval", approvalsWaiting: 1 }));
    const { unmount } = render(<RecruitmentStatusCard refreshKey={0} onOpenApprovals={open} />);
    fireEvent.click(await screen.findByRole("button", { name: "recruitment.openApprovals" }));
    expect(open).toHaveBeenCalledTimes(1);
    unmount();

    vi.mocked(invoke).mockResolvedValue(status({ approvalsWaiting: 0, offersWaiting: 0 }));
    render(<RecruitmentStatusCard refreshKey={1} onOpenApprovals={open} />);
    await screen.findByText(/recruitment\.progress/);
    expect(
      screen.queryByRole("button", { name: "recruitment.openApprovals" }),
    ).not.toBeInTheDocument();
  });

  it("says the squad wants nothing when there is no priority", async () => {
    vi.mocked(invoke).mockResolvedValue(
      status({ priorities: [], talks: [], blockers: [], lastSearch: null }),
    );
    render(<RecruitmentStatusCard refreshKey={0} />);

    expect(await screen.findByText("recruitment.noPriority")).toBeInTheDocument();
    expect(screen.queryByText(/recruitment\.blocker/)).not.toBeInTheDocument();
  });

  it("can start closed, keeping progress and blockers in view and the rest one press away", async () => {
    vi.mocked(invoke).mockResolvedValue(status());
    render(<RecruitmentStatusCard refreshKey={0} startsOpen={false} />);

    expect(await screen.findByText("recruitment.progress 19 25")).toBeInTheDocument();
    expect(screen.getByText(/^recruitment\.blocker\.noPlace/)).toBeVisible();
    expect(screen.getByText("Target")).not.toBeVisible();

    fireEvent.click(screen.getByRole("button", { name: "recruitment.showDetails" }));
    expect(screen.getByText("Target")).toBeVisible();
  });

  /**
   * Given a full list and an exchange in hand that waits for the manager's yes
   * Then the card names the player to be bought and the one who must leave, the stage, and what
   *      the plan is waiting for, so a plan that waits on the manager is not mistaken for inactivity.
   */
  it("shows the exchange in hand, its stage and what it waits for", async () => {
    vi.mocked(invoke).mockResolvedValue(
      status({
        exchange: {
          targetName: "Star",
          outgoingName: "Spare",
          stage: "makingRoom",
          waitingFor: "awaitingApproval",
          expires: "2026-09-15",
          gain: 12,
        },
      }),
    );
    render(<RecruitmentStatusCard refreshKey={0} />);

    expect(await screen.findByText("recruitment.exchange.title")).toBeInTheDocument();
    expect(
      screen.getByText("recruitment.exchange.stage.makingRoom Star Spare 12"),
    ).toBeInTheDocument();
    expect(
      screen.getByText("recruitment.exchange.waiting.awaitingApproval Spare"),
    ).toBeInTheDocument();
  });

  /**
   * Given a better player that nobody in the squad can be spared for
   * Then the card says that, rather than only that the list is full.
   */
  it("names the reason when a better player cannot be exchanged for", async () => {
    vi.mocked(invoke).mockResolvedValue(
      status({
        lastSearch: {
          date: "2026-08-01",
          weighed: 1,
          overpriced: 0,
          unaffordable: 0,
          unwilling: 0,
          not_possible: 0,
          not_worth_it: 0,
          no_better_player: 3,
          looked_for_upgrades: true,
          upgrade_waits_for_place: false,
          exchange_blocker: "noExpendable",
        },
      }),
    );
    render(<RecruitmentStatusCard refreshKey={0} />);

    expect(
      await screen.findByText("recruitment.exchange.blocker.noExpendable"),
    ).toBeInTheDocument();
    expect(screen.queryByText("recruitment.exchange.title")).not.toBeInTheDocument();
  });
});
