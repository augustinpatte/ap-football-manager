import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { PlayerData, TeamData, TransferOfferData } from "../../store/gameStore";
import type { TransferBidProjectionData } from "../../services/transfersService";
import { formatExactMoney } from "../../lib/helpers";
import { DEFAULT_BID_TERMS } from "./bidTerms";
import TransferBidModal from "./TransferBidModal";

// The language the mocked translation reports; a test sets it to read a date in another one.
const testLanguage = vi.hoisted(() => ({ current: "en" }));

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, string | number>) => {
      if (key === "transfers.makeBid") return "Make Transfer Bid";
      if (key === "transfers.playerValue") return `Value ${params?.value}`;
      if (key === "transfers.resumeNegotiationHint") return "Talks are still live with this club.";
      if (key === "transfers.bidAmount") return "Bid Amount";
      if (key === "transfers.bidImpactTitle") return "Projected impact";
      if (key === "transfers.bidImpactTransferBudget") {
        return `Transfer budget ${params?.before} -> ${params?.after}`;
      }
      if (key === "transfers.bidImpactCommitted") {
        return `Committed budget ${params?.budget} cash ${params?.cash}`;
      }
      if (key === "transfers.bidImpactBalance") {
        return `Club balance ${params?.before} -> ${params?.after}`;
      }
      if (key === "transfers.bidImpactWagePressure") {
        return `Projected wage budget usage ${params?.percent}%`;
      }
      if (key === "transfers.bidImpactWageBill") {
        return `Weekly wage bill ${params?.before} -> ${params?.after}`;
      }
      if (key === "transfers.bidImpactWeeklyWageBudget") {
        return `Weekly wage budget ${params?.budget}`;
      }
      if (key === "transfers.bidImpactIncomingWage") {
        return `Incoming wage ${params?.wage}`;
      }
      if (key === "transfers.bidImpactOverTransferBudget") {
        return "This bid exceeds your transfer budget";
      }
      if (key === "transfers.talksResumeOn") {
        return `Talks can resume on ${params?.date}`;
      }
      if (key === "transfers.bidImpactOverWagePolicy") {
        return "The board would refuse his wage";
      }
      if (key === "transfers.bidImpactOverBalance") {
        return "This bid would push the club into debt";
      }
      if (key === "transfers.negotiationPulse") return "Negotiation pulse";
      if (key === "transfers.negotiationRound") return `Round ${params?.count}`;
      if (key === "transfers.negotiationPatience") return "Patience";
      if (key === "transfers.negotiationTension") return "Tension";
      if (key === "transfers.negotiationHistory") return "Recent exchange";
      if (key === "transfers.lastBidLabel") return "Your last bid";
      if (key === "transfers.lastClubSignalLabel") return "Their last signal";
      if (key === "transfers.bidAccepted") return "Bid accepted";
      if (key === "transfers.bidRejected") return "Bid rejected";
      if (key === "transfers.bidCountered") return "Bid countered";
      if (key === "transfers.submitBid") return "Submit Bid";
      if (key === "transfers.submitting") return "Submitting";
      if (key === "transfers.close") return "Close";
      if (key === "transfers.bidBlockedPendingRegistration") {
        return "Already agreed — awaiting registration";
      }
      return key;
    },
    i18n: { language: testLanguage.current },
  }),
}));

function createTeam(overrides: Partial<TeamData> = {}): TeamData {
  return {
    id: "team-1",
    name: "User FC",
    short_name: "USR",
    country: "England",
    city: "London",
    stadium_name: "User Ground",
    stadium_capacity: 25000,
    finance: 5000000,
    manager_id: "manager-1",
    reputation: 50,
    wage_budget: 50000,
    transfer_budget: 2000000,
    season_income: 0,
    season_expenses: 0,
    formation: "4-4-2",
    play_style: "Balanced",
    training_focus: "Physical",
    training_intensity: "Medium",
    training_schedule: "Balanced",
    founded_year: 1900,
    colors: {
      primary: "#111111",
      secondary: "#ffffff",
    },
    facilities: {
      training: 1,
      medical: 1,
      scouting: 1,
    },
    starting_xi_ids: [],
    match_roles: {
      captain: null,
      vice_captain: null,
      penalty_taker: null,
      free_kick_taker: null,
      corner_taker: null,
    },
    form: [],
    history: [],
    ...overrides,
  };
}

function createPlayer(overrides: Partial<PlayerData> = {}): PlayerData {
  return {
    id: "player-1",
    match_name: "J. Smith",
    full_name: "John Smith",
    date_of_birth: "2000-01-01",
    nationality: "England",
    position: "Forward",
    natural_position: "Forward",
    alternate_positions: [],
    training_focus: null,
    attributes: {
      pace: 60,
      stamina: 60,
      strength: 60,
      agility: 60,
      passing: 60,
      shooting: 60,
      tackling: 60,
      dribbling: 60,
      defending: 60,
      positioning: 60,
      vision: 60,
      decisions: 60,
      composure: 60,
      aggression: 60,
      teamwork: 60,
      leadership: 60,
      handling: 30,
      reflexes: 30,
      aerial: 60,
    },
    condition: 90,
    morale: 70,
    injury: null,
    team_id: "team-2",
    retired: false,
    contract_end: "2028-06-30",
    wage: 1000,
    market_value: 1000000,
    stats: {
      appearances: 0,
      goals: 0,
      assists: 0,
      clean_sheets: 0,
      yellow_cards: 0,
      red_cards: 0,
      avg_rating: 0,
      minutes_played: 0,
    },
    career: [],
    transfer_listed: true,
    loan_listed: false,
    transfer_offers: [],
    traits: [],
    ...overrides,
  };
}

function createOffer(overrides: Partial<TransferOfferData> = {}): TransferOfferData {
  return {
    id: "offer-1",
    from_team_id: "team-1",
    fee: 1200000,
    wage_offered: 0,
    last_manager_fee: 1000000,
    negotiation_round: 2,
    suggested_counter_fee: 1500000,
    status: "Pending",
    date: "2026-08-01",
    ...overrides,
  };
}

function createProjection(
  overrides: Partial<TransferBidProjectionData["projection"]> = {},
): TransferBidProjectionData["projection"] {
  return {
    transfer_budget_before: 2000000,
    transfer_budget_after: 800000,
    finance_before: 5000000,
    finance_after: 3800000,
    annual_wage_bill_before: 1000,
    annual_wage_bill_after: 2000,
    annual_wage_budget: 50000,
    current_weekly_wage_spend: 1000,
    projected_weekly_wage_spend: 2000,
    weekly_wage_budget: 5000,
    incoming_player_weekly_wage: 1000,
    projected_wage_budget_usage_pct: 4,
    exceeds_transfer_budget: false,
    exceeds_finance: false,
    blocked_by_wage_policy: false,
    ...overrides,
  };
}

describe("TransferBidModal", () => {
  // Regression: `bidResult` is a *decision* the UI switches on, and the reason a bid failed used
  // to be stuffed into the same variable — which only type-checked because the hook's catch was
  // `any`. Typing the catch properly made the screen show the literal word "error" instead of
  // what went wrong. This asserts the message reaches the user, so the two cannot be merged back.
  it("shows why a bid failed, not the word error", () => {
    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="1.5"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1500000}
        bidProjection={createProjection()}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult={"error"}
        bidError="Your club cannot afford this fee."
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText("Your club cannot afford this fee.")).toBeInTheDocument();
    expect(screen.queryByText("error")).not.toBeInTheDocument();
  });

  /**
   * Given a club with money already committed to agreed deals that wait to register
   * When the bid form shows the projection
   * Then it says how much budget and cash those deals hold, and says nothing when there are none.
   */
  it("names what is already committed to agreed deals, only when something is", () => {
    const props = {
      bidTarget: createPlayer(),
      teams: [createTeam(), createTeam({ id: "team-2", name: "Seller FC" })],
      bidAmount: "1.0",
      onBidAmountChange: vi.fn(),
      bidTerms: DEFAULT_BID_TERMS,
      onBidTermsChange: vi.fn(),
      myTeam: createTeam(),
      bidFee: 1000000,
      bidFeedback: null,
      activeBidOffer: null,
      hasExistingOffer: false,
      bidResult: null,
      bidLoading: false,
      bidSubmitDisabled: false,
      onSubmit: vi.fn(),
      onClose: vi.fn(),
    };
    const committed = (overrides: Parameters<typeof createProjection>[0]) => {
      const { unmount } = render(
        <TransferBidModal {...props} bidProjection={createProjection(overrides)} />,
      );
      const line = screen.queryByText(/^Committed budget/);
      const text = line?.textContent ?? null;
      unmount();
      return text;
    };

    expect(committed({})).toBeNull();
    // Budget only, cash only, and both: each is named, with its own amount.
    expect(committed({ pending_commitments_budget: 800000 })).toMatch(/budget .*800.*cash .*0/);
    expect(committed({ pending_commitments_cash: 650000 })).toMatch(/budget .*0.*cash .*650/);
    expect(
      committed({ pending_commitments_budget: 800000, pending_commitments_cash: 650000 }),
    ).toMatch(/budget .*800.*cash .*650/);
  });

  /**
   * Given a bid form with deal terms wired in, for a player who would value a promise
   * When the manager changes the payment plan, the clause and the bonus, and ticks the promise
   * Then each change reaches the parent whole, and the promise option exists only for him.
   */
  it("edits the deal terms and offers the promise only where the backend allows it", () => {
    const onBidTermsChange = vi.fn();
    const baseProps = {
      bidTarget: createPlayer(),
      teams: [createTeam(), createTeam({ id: "team-2", name: "Seller FC" })],
      bidAmount: "1.0",
      onBidAmountChange: vi.fn(),
      bidTerms: {
        instalments: "1",
        sellOnPct: "0",
        signingBonusMillions: "0",
        promise: false,
        playerWage: "",
        playerYears: "",
      },
      onBidTermsChange,
      myTeam: createTeam(),
      bidFee: 1000000,
      bidFeedback: null,
      activeBidOffer: null,
      hasExistingOffer: false,
      bidResult: null,
      bidLoading: false,
      bidSubmitDisabled: false,
      onSubmit: vi.fn(),
      onClose: vi.fn(),
    };

    const { unmount } = render(
      <TransferBidModal
        {...baseProps}
        bidProjection={createProjection({ stepping_stone_available: false })}
      />,
    );
    expect(screen.queryByLabelText("transfers.promise.label")).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("transfers.terms.sellOn"), { target: { value: "15" } });
    expect(onBidTermsChange).toHaveBeenLastCalledWith({ ...baseProps.bidTerms, sellOnPct: "15" });
    fireEvent.change(screen.getByLabelText("transfers.terms.signingBonus"), {
      target: { value: "0.5" },
    });
    expect(onBidTermsChange).toHaveBeenLastCalledWith({
      ...baseProps.bidTerms,
      signingBonusMillions: "0.5",
    });
    unmount();

    render(
      <TransferBidModal
        {...baseProps}
        bidProjection={createProjection({ stepping_stone_available: true })}
      />,
    );
    fireEvent.click(screen.getByLabelText("transfers.promise.label"));
    expect(onBidTermsChange).toHaveBeenLastCalledWith({ ...baseProps.bidTerms, promise: true });
  });

  /**
   * Given a player who is hesitant and has just asked for a better contract
   * When the form is shown and the manager takes his terms
   * Then his view of the move is shown, and one click puts his wage and length into the offer.
   */
  it("shows the player's view and lets the manager meet the terms he asks for", () => {
    const onBidTermsChange = vi.fn();
    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="3.0"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={onBidTermsChange}
        myTeam={createTeam()}
        bidFee={3000000}
        bidProjection={createProjection({
          player_outlook: {
            interest: "hesitant",
            expected_wage: 12000,
            expected_years: 3,
            asks_wage: 14000,
            asks_years: 3,
          },
        })}
        bidFeedback={{
          mood: "guarded",
          headline_key: "transfers.transferFeedbackPlayerWantsMoreHeadline",
          detail_key: "transfers.transferFeedbackPlayerWantsMoreDetail",
          tension: 40,
          patience: 60,
          round: 1,
          params: { fee: "3000000", wage: "14000", years: "3" },
        }}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult="rejected"
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText(/transfers\.playerTerms\.outlookHesitant/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "transfers.playerTerms.meetTerms" }));
    expect(onBidTermsChange).toHaveBeenLastCalledWith({
      ...DEFAULT_BID_TERMS,
      playerWage: "14000",
      playerYears: "3",
    });
  });

  /**
   * Given the clubs have agreed and the player's step is next
   * When the form is shown
   * Then it says the clubs agreed and the contract is next, the contract the player would sign is
   * in the fields, and the button now puts that contract to him (it is not "accepted").
   */
  it("shows the player's step after the clubs agree and offers to put the contract to him", () => {
    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="3.0"
        onBidAmountChange={vi.fn()}
        bidTerms={{ ...DEFAULT_BID_TERMS, playerWage: "13000", playerYears: "3" }}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={3000000}
        bidProjection={createProjection()}
        bidFeedback={{
          mood: "positive",
          headline_key: "transfers.transferFeedbackPlayerTermsHeadline",
          detail_key: "transfers.transferFeedbackPlayerTermsDetail",
          tension: 20,
          patience: 70,
          round: 1,
          params: { fee: "3000000", wage: "13000", years: "3" },
        }}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult="player_talks"
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText("transfers.bidPlayerTalks")).toBeInTheDocument();
    expect(screen.queryByText("Bid accepted")).toBeNull();
    expect(screen.getByRole("button", { name: "transfers.submitPlayerTerms" })).toBeEnabled();
    expect(screen.getByLabelText("transfers.playerTerms.wage")).toHaveValue(13000);
  });

  /**
   * Given a projection of a three-payment bid with a bonus
   * When the form is shown
   * Then it says what is paid now, what follows, and the bonus.
   */
  it("shows what is paid now, what follows and the bonus", () => {
    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="3.0"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={3000000}
        bidProjection={createProjection({
          cash_due_on_completion: 1000002,
          later_instalments: 2,
          later_instalment_amount: 999999,
          signing_bonus: 250000,
        })}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult={null}
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText(/transfers\.terms\.projectionInstalments/)).toBeInTheDocument();
    expect(screen.getByText(/transfers\.terms\.projectionBonus/)).toBeInTheDocument();
  });

  /**
   * Given deal terms the backend would refuse (a clause of 99%)
   * When the form is shown
   * Then it says so in an alert tied to the offending fields, rather than leaving Submit dead.
   */
  it("explains invalid deal terms next to the fields", () => {
    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="1.0"
        onBidAmountChange={vi.fn()}
        bidTerms={{ ...DEFAULT_BID_TERMS, sellOnPct: "99" }}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1000000}
        bidProjection={createProjection()}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult={null}
        bidLoading={false}
        bidSubmitDisabled={true}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByRole("alert")).toHaveTextContent("transfers.terms.invalid");
    expect(screen.getByLabelText("transfers.terms.sellOn")).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByLabelText("transfers.terms.sellOn")).toHaveAccessibleDescription(
      /transfers\.terms\.invalid/,
    );
  });

  it("renders the active negotiation state for an existing offer", () => {
    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="1.5"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1500000}
        bidProjection={createProjection()}
        bidFeedback={{
          mood: "firm",
          headline_key: "headline",
          detail_key: "detail",
          tension: 40,
          patience: 70,
          round: 2,
          params: { fee: "1500000" },
        }}
        activeBidOffer={createOffer()}
        hasExistingOffer={true}
        bidResult={"counter_offer"}
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText("John Smith")).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Make Transfer Bid" })).toBeInTheDocument();
    expect(screen.getByText("Talks are still live with this club.")).toBeInTheDocument();
    expect(screen.getByText("Recent exchange")).toBeInTheDocument();
    expect(screen.getByText("Bid countered")).toBeInTheDocument();
    expect(screen.getByText(/Transfer budget/)).toBeInTheDocument();
    // Wage impact now shows the weekly before → after breakdown with exact money
    // (not just a % and not abbreviated) (#300). Expected values are computed with
    // the same formatter the component uses, so the assertion stays locale-robust
    // while still catching abbreviation / interpolation / wrong-value regressions.
    expect(
      screen.getByText(`Weekly wage bill ${formatExactMoney(1000)} -> ${formatExactMoney(2000)}`),
    ).toBeInTheDocument();
    expect(screen.getByText(`Weekly wage budget ${formatExactMoney(5000)}`)).toBeInTheDocument();
    expect(screen.getByText(`Incoming wage ${formatExactMoney(1000)}`)).toBeInTheDocument();
  });

  /**
   * Given the backend says the board would refuse the player's wage
   * When the bid panel shows the projection
   * Then the warning is there before anything is sent, and not when the wage is fine.
   */
  it("warns before sending when the board would refuse the wage", () => {
    const props = {
      bidTarget: createPlayer(),
      teams: [createTeam(), createTeam({ id: "team-2", name: "Seller FC" })],
      bidAmount: "1.5",
      onBidAmountChange: vi.fn(),
      bidTerms: DEFAULT_BID_TERMS,
      onBidTermsChange: vi.fn(),
      myTeam: createTeam(),
      bidFee: 1500000,
      bidFeedback: null,
      activeBidOffer: null,
      hasExistingOffer: false,
      bidResult: null,
      bidLoading: false,
      bidSubmitDisabled: false,
      onSubmit: vi.fn(),
      onClose: vi.fn(),
    };
    const { rerender } = render(<TransferBidModal {...props} bidProjection={createProjection()} />);
    expect(screen.queryByText("The board would refuse his wage")).not.toBeInTheDocument();

    rerender(
      <TransferBidModal
        {...props}
        bidProjection={createProjection({ blocked_by_wage_policy: true })}
      />,
    );

    expect(screen.getByText("The board would refuse his wage")).toBeInTheDocument();
  });

  /**
   * Given the backend says talks are broken off until 28 August
   * When the bid panel shows
   * Then it says when talks can resume and offers no amount to bid and no submit.
   */
  /**
   * Given the player reads the game in German
   * When the bid panel names the day talks can resume
   * Then the date is in German ("Freitag, 28. August 2026"), not the English default.
   */
  it("writes the day talks can resume in the player's language", () => {
    testLanguage.current = "de";
    try {
      render(
        <TransferBidModal
          bidTarget={createPlayer()}
          teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
          bidAmount="1.5"
          onBidAmountChange={vi.fn()}
          bidTerms={DEFAULT_BID_TERMS}
          onBidTermsChange={vi.fn()}
          myTeam={createTeam()}
          bidFee={1500000}
          bidProjection={createProjection()}
          bidFeedback={null}
          activeBidOffer={null}
          hasExistingOffer={false}
          talksResumeOn="2026-08-28"
          bidResult={null}
          bidLoading={false}
          bidSubmitDisabled={true}
          onSubmit={vi.fn()}
          onClose={vi.fn()}
        />,
      );

      expect(screen.getByRole("status")).toHaveTextContent("Freitag, 28. August 2026");
    } finally {
      testLanguage.current = "en";
    }
  });

  it("replaces the form with the day talks can resume when they are broken off", () => {
    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="1.5"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1500000}
        bidProjection={createProjection()}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        talksResumeOn="2026-08-28"
        bidResult={null}
        bidLoading={false}
        bidSubmitDisabled={true}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByRole("status")).toHaveTextContent(/Talks can resume on .*2026/);
    expect(screen.queryByLabelText(/bid amount/i)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /submit/i })).not.toBeInTheDocument();
  });

  it("wires input, submit, and close interactions through props", () => {
    const onBidAmountChange = vi.fn();
    const onSubmit = vi.fn();
    const onClose = vi.fn();

    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="1.0"
        onBidAmountChange={onBidAmountChange}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1000000}
        bidProjection={createProjection()}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult={null}
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={onSubmit}
        onClose={onClose}
      />,
    );

    fireEvent.change(screen.getByLabelText("Bid Amount"), {
      target: { value: "2.0" },
    });
    const submitButton = screen.getByRole("button", { name: "Submit Bid" });
    const closeButton = screen.getByRole("button", { name: "Close" });

    fireEvent.click(submitButton);
    fireEvent.click(closeButton);

    expect(onBidAmountChange).toHaveBeenCalledWith("2.0");
    expect(onSubmit).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(submitButton).toHaveAttribute("type", "button");
    expect(closeButton).toHaveAttribute("type", "button");
    expect(submitButton).not.toBeDisabled();
  });

  it("blocks and explains when the player already has a pending registration", () => {
    // Reachable from a profile / squad / scouting action even though the market
    // list hides such players. The form must self-block regardless of what the
    // parent passes for bidSubmitDisabled.
    const target = createPlayer({
      transfer_offers: [createOffer({ status: "PendingRegistration" })],
    });

    render(
      <TransferBidModal
        bidTarget={target}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="1.0"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1000000}
        bidProjection={createProjection()}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult={null}
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText("Already agreed — awaiting registration")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Submit Bid" })).toBeDisabled();
  });

  it("also blocks when the pending registration is a loan offer", () => {
    const target = createPlayer({
      transfer_offers: [],
      loan_offers: [
        {
          id: "loan-offer-1",
          from_team_id: "team-1",
          parent_team_id: "team-2",
          start_date: "2026-08-01",
          end_date: "2027-01-01",
          wage_contribution_pct: 75,
          status: "PendingRegistration",
          date: "2026-08-01",
        },
      ],
    });

    render(
      <TransferBidModal
        bidTarget={target}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="1.0"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1000000}
        bidProjection={createProjection()}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult={null}
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText("Already agreed — awaiting registration")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Submit Bid" })).toBeDisabled();
  });

  /**
   * Given a bid target whose `position` is the legacy bucket and whose natural position is granular
   * When the bid modal opens
   * Then the badge reads the granular position.
   */
  it("badges the player by their granular natural position", () => {
    render(
      <TransferBidModal
        bidTarget={createPlayer({ position: "Defender", natural_position: "LeftBack" })}
        teams={[createTeam(), createTeam({ id: "team-2", name: "Seller FC" })]}
        bidAmount="1.5"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1500000}
        bidProjection={createProjection()}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult={null}
        bidError={null}
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText("common.posAbbr.LeftBack")).toBeInTheDocument();
  });

  /**
   * Given the dialog is open over a button that had focus
   * When it opens, Tab is pressed on its last control, and then Escape
   * Then focus starts inside it, Tab wraps instead of leaving it, and Escape asks to close.
   */
  it("takes focus, traps Tab and closes on Escape", () => {
    const onClose = vi.fn();
    const opener = document.createElement("button");
    document.body.appendChild(opener);
    opener.focus();

    render(
      <TransferBidModal
        bidTarget={createPlayer()}
        teams={[createTeam()]}
        bidAmount="1.0"
        onBidAmountChange={vi.fn()}
        bidTerms={DEFAULT_BID_TERMS}
        onBidTermsChange={vi.fn()}
        myTeam={createTeam()}
        bidFee={1000000}
        bidProjection={createProjection()}
        bidFeedback={null}
        activeBidOffer={null}
        hasExistingOffer={false}
        bidResult={null}
        bidLoading={false}
        bidSubmitDisabled={false}
        onSubmit={vi.fn()}
        onClose={onClose}
      />,
    );

    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveFocus();
    const controls = dialog.querySelectorAll<HTMLElement>(
      "button:not([disabled]), input:not([disabled]), select:not([disabled])",
    );
    const last = controls[controls.length - 1];
    last.focus();
    fireEvent.keyDown(last, { key: "Tab" });
    expect(dialog.contains(document.activeElement)).toBe(true);
    expect(document.activeElement).toBe(controls[0]);

    fireEvent.keyDown(window, { key: "Escape" });

    expect(onClose).toHaveBeenCalledTimes(1);
    opener.remove();
  });
});
