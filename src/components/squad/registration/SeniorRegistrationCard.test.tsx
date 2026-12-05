import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { SeniorPlaces } from "../../../services/squadManagementService";
import type { GameStateData } from "../../../store/gameStore";
import SeniorRegistrationCard from "./SeniorRegistrationCard";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, unknown>) =>
      params ? `${key} ${Object.values(params).join(" ")}` : key,
    i18n: { language: "en" },
  }),
}));

const places = (overrides: Partial<SeniorPlaces> = {}): SeniorPlaces => ({
  limit: 30,
  registered: 18,
  loaned_in: 0,
  held: [
    {
      player_id: "away",
      player_name: "Fortuny",
      reason: "loanReturn",
      other_club: "Castilla",
      date: "2027-06-30",
    },
    {
      player_id: "bought",
      player_name: "Arrival",
      reason: "pendingTransfer",
      other_club: "Arsenal",
      date: "2027-01-01",
    },
  ],
  given_up: [],
  unregistered: [{ player_id: "bench", player_name: "Endrick" }],
  youth: 35,
  usable: 10,
  ...overrides,
});

const game = {} as GameStateData;

function answering(answer: SeniorPlaces) {
  vi.mocked(invoke).mockImplementation(async (command) =>
    command === "get_senior_places" ? answer : game,
  );
}

async function open() {
  fireEvent.click(await screen.findByRole("button", { name: "registration.show" }));
}

describe("SeniorRegistrationCard", () => {
  beforeEach(() => vi.mocked(invoke).mockReset());

  it("states the list, the held places and the usable ones", async () => {
    answering(places());
    render(<SeniorRegistrationCard gameState={game} />);
    expect(await screen.findByText("registration.summary 18 30 2 10")).toBeInTheDocument();
  });

  it("explains each held place with its player, reason, club and date", async () => {
    answering(places());
    render(<SeniorRegistrationCard gameState={game} />);
    await open();
    const row = screen.getByRole("listitem", { name: "Fortuny" });
    expect(within(row).getByText(/registration\.reason\.loanReturn Castilla/)).toBeInTheDocument();
    const arrival = screen.getByRole("listitem", { name: "Arrival" });
    expect(
      within(arrival).getByText(/registration\.reason\.pendingTransfer Arsenal/),
    ).toBeInTheDocument();
    // An agreed deal is a commitment to another club: nothing to give up.
    expect(within(arrival).queryByRole("button", { name: /giveUp/ })).not.toBeInTheDocument();
  });

  it("gives up a return place only after the consequence is confirmed", async () => {
    answering(places());
    const update = vi.fn();
    render(<SeniorRegistrationCard gameState={game} onGameUpdate={update} />);
    await open();

    fireEvent.click(screen.getByRole("button", { name: "registration.giveUpFor Fortuny" }));
    expect(screen.getByText(/registration\.consequence Fortuny Castilla/)).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith("set_loan_return_place", expect.anything());

    fireEvent.click(screen.getByRole("button", { name: "registration.confirmGiveUp" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_loan_return_place", {
        playerId: "away",
        held: false,
      }),
    );
    expect(update).toHaveBeenCalledWith(game);
  });

  it("registers an unregistered player while a place is free", async () => {
    answering(places());
    render(<SeniorRegistrationCard gameState={game} />);
    await open();
    fireEvent.click(screen.getByRole("button", { name: "registration.registerFor Endrick" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_player_squad_role", {
        playerId: "bench",
        squadRole: "Senior",
      }),
    );
  });

  it("says why nobody can be registered when no place is usable", async () => {
    answering(places({ usable: 0 }));
    render(<SeniorRegistrationCard gameState={game} />);
    await open();
    expect(screen.getByRole("button", { name: "registration.registerFor Endrick" })).toBeDisabled();
    expect(screen.getByText("registration.noPlace")).toBeInTheDocument();
  });

  it("draws nothing until the backend has answered", () => {
    vi.mocked(invoke).mockImplementation(async () => undefined);
    const { container } = render(<SeniorRegistrationCard gameState={game} />);
    expect(container).toBeEmptyDOMElement();
  });
});
