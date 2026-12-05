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
  },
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
});
