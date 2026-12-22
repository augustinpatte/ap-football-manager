import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { SeniorPlaces, SigningPlace } from "../../../services/squadManagementService";
import { type GameStateData, useGameStore } from "../../../store/gameStore";
import { createPlayer, createTeam } from "../../../test-utils/factories";
import FreeAgentContractModal from "../../transfers/FreeAgentContractModal";
import LoanOfferModal from "../../transfers/LoanOfferModal";
import TransferBidModal, { type TransferBidFormProps } from "../../transfers/TransferBidModal";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, unknown>) =>
      params ? `${key} ${Object.values(params).join(" ")}` : key,
    i18n: { language: "en" },
  }),
}));

const signingPlace = (overrides: Partial<SigningPlace> = {}): SigningPlace => ({
  limit: 30,
  registered: 19,
  held: 11,
  loan_returns: 10,
  pending_transfers: 1,
  pending_loans: 0,
  usable: 0,
  own_place_held: false,
  already_at_club: false,
  places_to_free: 1,
  registers_on: "2027-01-01",
  place_known_on: null,
  ...overrides,
});

const PLENTY = { registered: 22, held: 1, loan_returns: 1, pending_transfers: 0, usable: 7 };

const seniorPlaces: SeniorPlaces = {
  limit: 30,
  registered: 19,
  loaned_in: 0,
  held: [
    {
      player_id: "away",
      player_name: "Fortuny",
      reason: "loanReturn",
      other_club: "Castilla",
      date: "2027-06-30",
    },
  ],
  given_up: [],
  unregistered: [],
  youth: 0,
  usable: 0,
};

const game = {
  clock: { current_date: "2026-11-22T00:00:00Z", start_date: "2026-07-01T00:00:00Z" },
  manager: { nationality: "ENG" },
  teams: [],
  players: [],
  staff: [],
  messages: [],
  leagues: [],
} as unknown as GameStateData;

let answer: SigningPlace;

beforeEach(() => {
  vi.clearAllMocks();
  answer = signingPlace();
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "get_signing_place") return answer;
    if (command === "get_senior_places") return seniorPlaces;
    if (command === "set_loan_return_place") {
      // The backend gives the place up: the next reading has room.
      answer = signingPlace({ held: 10, usable: 1, places_to_free: 0 });
      return { ...game, messages: [] };
    }
    return null;
  });
  useGameStore.setState({ gameState: game });
});

const target = createPlayer({ id: "target", team_id: "other" });

function BidHost(props: Partial<TransferBidFormProps>) {
  const [amount, setAmount] = useState("5");
  return (
    <TransferBidModal
      bidTarget={target}
      teams={[createTeam()]}
      bidAmount={amount}
      onBidAmountChange={setAmount}
      bidTerms={{
        instalments: "1",
        sellOnPct: "",
        signingBonusMillions: "",
        playerWage: "",
        playerYears: "",
        promise: false,
      }}
      onBidTermsChange={vi.fn()}
      myTeam={null}
      bidFee={5_000_000}
      bidProjection={null}
      bidFeedback={null}
      activeBidOffer={null}
      hasExistingOffer={false}
      bidResult={null}
      bidLoading={false}
      bidSubmitDisabled={false}
      onSubmit={vi.fn()}
      onClose={vi.fn()}
      {...props}
    />
  );
}

function loanForm() {
  return (
    <LoanOfferModal
      loanTarget={target}
      teams={[createTeam()]}
      periodId=""
      periodOptions={[]}
      selectedEndDate="2027-06-30"
      onPeriodChange={vi.fn()}
      wageContributionPct={50}
      onWageContributionChange={vi.fn()}
      buyOptionEnabled={false}
      buyOptionFee=""
      onBuyOptionEnabledChange={vi.fn()}
      onBuyOptionFeeChange={vi.fn()}
      result={null}
      error={null}
      loading={false}
      submitDisabled={false}
      onSubmit={vi.fn()}
      onClose={vi.fn()}
    />
  );
}

function freeAgentForm() {
  return (
    <FreeAgentContractModal
      player={target}
      teams={[createTeam()]}
      wage="1000"
      onWageChange={vi.fn()}
      contractLength="2"
      onContractLengthChange={vi.fn()}
      projection={null}
      talkPanel={{
        squadCapacity: null,
        interest: null,
        talk: null,
        rivals: [],
        busy: false,
        onAcceptCounter: vi.fn(),
        onWithdraw: vi.fn(),
      }}
      errorMessage={null}
      submitting={false}
      submitDisabled={false}
      onSubmit={vi.fn()}
      onClose={vi.fn()}
    />
  );
}

describe("the senior places told inside an offer form", () => {
  /**
   * Given 19 seniors registered and 11 places held
   * When a bid is opened
   * Then the figures, the reasons, the missing place and the registration day are all said, and
   *   the fee can still be offered.
   */
  it("warns before a bid without stopping the talks about the fee", async () => {
    render(<BidHost />);

    expect(await screen.findByText(/registration.summary 19 30 11 0/)).toBeInTheDocument();
    expect(screen.getByText("registration.deal.heldFor 10 1")).toBeInTheDocument();
    expect(screen.getByText("registration.deal.blocked 1")).toBeInTheDocument();
    expect(screen.getByText("registration.deal.stops.contract")).toBeInTheDocument();
    expect(screen.getByText("registration.deal.noneKnown")).toBeInTheDocument();
    expect(screen.getByText(/registration.deal.registersOn/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "transfers.submitBid" })).toBeEnabled();
  });

  /**
   * Given the clubs agreed and still no place
   * When the player's contract is the next step
   * Then it cannot be sent, and the button is described by the reason.
   */
  it("stops the contract that registration is certain to refuse", async () => {
    render(<BidHost bidResult="player_talks" />);
    await screen.findByText("registration.deal.blocked 1");

    const submit = screen.getByRole("button", { name: "transfers.submitPlayerTerms" });
    expect(submit).toBeDisabled();
    expect(submit).toHaveAccessibleDescription(/registration.deal.blocked/);
  });

  /**
   * Given a loan offer and a free agent's contract, each agreed in one step
   * When no place is free, and then when one is
   * Then the offer cannot be sent, and then it can.
   */
  it.each([
    ["loan", loanForm, "transfers.submitLoanOffer"],
    ["free agent", freeAgentForm, "playerProfile.renewalSubmit"],
  ])("holds back a %s offer only while no place is free", async (_, form, label) => {
    render(form());
    await screen.findByText("registration.deal.stops.offer");
    expect(screen.getByRole("button", { name: label })).toBeDisabled();

    answer = signingPlace({ ...PLENTY, places_to_free: 0 });
    act(() => useGameStore.setState({ gameState: { ...game } }));
    await waitFor(() => expect(screen.getByRole("button", { name: label })).toBeEnabled());
  });

  /**
   * Given a club with seven usable places
   * When a bid is opened
   * Then the figures are there and no warning is.
   */
  it("does not warn a club that has room", async () => {
    answer = signingPlace({ ...PLENTY, places_to_free: 0 });
    render(<BidHost bidResult="player_talks" />);
    await screen.findByText(/registration.summary 22 30 1 7/);
    for (const warning of ["blocked", "lastPlace", "ownPlace", "stops", "noneKnown", "knownOn"]) {
      expect(screen.queryByText(new RegExp(`deal.${warning}`))).not.toBeInTheDocument();
    }
    expect(screen.getByRole("button", { name: "transfers.submitPlayerTerms" })).toBeEnabled();
  });

  /**
   * Given a place already held for this deal, the last place, and a known departure
   * When each is read
   * Then each is said in its own words.
   */
  it.each([
    [{ usable: 1, places_to_free: 0, own_place_held: true }, "registration.deal.ownPlace 0"],
    [{ usable: 1, places_to_free: 0 }, "registration.deal.lastPlace 0"],
    [{ place_known_on: "2027-01-31" }, /registration.deal.knownOn/],
  ])("names the case %o", async (overrides, sentence) => {
    answer = signingPlace(overrides);
    render(<BidHost />);
    expect(await screen.findByText(sentence)).toBeInTheDocument();
  });

  /**
   * Given a bid being typed and no free place
   * When a held place is given up from inside the form
   * Then the consequence was said first, the warning goes, and the amount typed is still there.
   */
  it("lets a held place be given up without losing the offer", async () => {
    render(<BidHost bidResult="player_talks" />);
    fireEvent.change(await screen.findByLabelText("transfers.bidAmount"), {
      target: { value: "7.5" },
    });
    fireEvent.click(await screen.findByRole("button", { name: "registration.deal.manage" }));
    fireEvent.click(await screen.findByRole("button", { name: "registration.giveUpFor Fortuny" }));
    expect(screen.getByText(/registration.consequence Fortuny/)).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "registration.hide" })).toHaveLength(1);
    expect(invoke).not.toHaveBeenCalledWith("set_loan_return_place", expect.anything());
    fireEvent.click(screen.getByRole("button", { name: /registration.confirmGiveUp/ }));

    await waitFor(() =>
      expect(screen.queryByText(/registration.deal.blocked/)).not.toBeInTheDocument(),
    );
    expect(screen.getByLabelText("transfers.bidAmount")).toHaveValue(7.5);
    expect(screen.getByRole("button", { name: "transfers.submitPlayerTerms" })).toBeEnabled();
  });

  /**
   * Given a list full of registered players, with nothing held
   * When a deal is opened
   * Then managing held places, which could free nothing, is not offered, and what does free one is said.
   */
  it("says what frees a place when none is held", async () => {
    answer = signingPlace({ registered: 30, held: 0, loan_returns: 0, pending_transfers: 0 });
    render(<BidHost />);
    expect(await screen.findByText("registration.noPlace")).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "registration.deal.manage" }),
    ).not.toBeInTheDocument();
  });

  /**
   * Given a list that cannot be read
   * When a loan is prepared
   * Then nothing is claimed and nothing is blocked: the backend still checks.
   */
  it("claims nothing when the list cannot be read", async () => {
    vi.mocked(invoke).mockRejectedValue("be.error.x");
    render(loanForm());
    expect(await screen.findByText("registration.deal.unread")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "transfers.submitLoanOffer" })).toBeEnabled();
  });

  /**
   * Given an answer about one player still on its way
   * When the form moves to another player
   * Then the late answer is not shown for him.
   */
  it("never shows one player's answer for another", async () => {
    let late: (value: SigningPlace) => void = () => {};
    vi.mocked(invoke).mockImplementation((_, args) =>
      (args as { playerId: string }).playerId === "target"
        ? new Promise((resolve) => {
            late = resolve;
          })
        : Promise.resolve(signingPlace({ ...PLENTY, places_to_free: 0 })),
    );
    const { rerender } = render(<BidHost />);
    rerender(<BidHost bidTarget={createPlayer({ id: "second", team_id: "other" })} />);
    await screen.findByText(/registration.summary 22 30 1 7/);
    await act(async () => late(signingPlace()));
    expect(screen.queryByText(/registration.deal.blocked/)).not.toBeInTheDocument();
  });
});
