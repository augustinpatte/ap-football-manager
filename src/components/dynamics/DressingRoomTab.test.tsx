import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { DressingRoom } from "../../services/dynamicsService";
import type { GameStateData } from "../../store/gameStore";
import DressingRoomTab from "./DressingRoomTab";

// The service is the IPC boundary; what the backend reads out of a career is the Rust tests'.
const service = vi.hoisted(() => ({ getDressingRoom: vi.fn(), welcomeNewcomer: vi.fn() }));
vi.mock("../../services/dynamicsService", () => service);
vi.mock("../interactions/InteractionLauncher", () => ({
  default: ({ onHeld }: { onHeld?: () => void }) => (
    <button type="button" onClick={onHeld}>
      team meeting launcher
    </button>
  ),
}));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: Record<string, unknown>) => {
      // A backend refusal is shown only when it is worded, as the real translator does.
      if (key.startsWith("be.error.")) return `refused: ${key}`;
      return options && Object.keys(options).length > 0 ? `${key} ${JSON.stringify(options)}` : key;
    },
    i18n: { language: "en" },
  }),
}));

const gameState = {
  manager: { team_id: "club" },
  clock: { current_date: "2027-02-22" },
  career_token: 1,
} as unknown as GameStateData;

const room = (over: Partial<DressingRoom> = {}): DressingRoom => ({
  clubId: "club",
  matchesRecorded: 12,
  partialEvidence: false,
  mood: "low",
  cohesion: "middle",
  unsettledStarters: 1,
  settledStarters: 6,
  members: [
    {
      playerId: "cap",
      name: "Ana Captain",
      tier: "leader",
      factors: ["captain", "longService"],
      morale: "low",
      outlook: "flat",
    },
    {
      playerId: "new",
      name: "Ned New",
      tier: "newcomer",
      factors: ["newArrival"],
      morale: "middle",
      outlook: "steady",
    },
  ],
  partnerships: [
    { firstId: "cap", firstName: "Ana Captain", secondId: "b", secondName: "Ben", starts: 9 },
  ],
  newcomers: [
    { playerId: "new", name: "Ned New", arrivedOn: "2027-02-01", appearances: 1, welcomed: false },
  ],
  concerns: [{ playerId: "cap", name: "Ana Captain", category: "Contract", serious: true }],
  events: [
    {
      date: "2027-02-15",
      kind: "moodChanged",
      playerId: null,
      playerName: null,
      band: "low",
    },
  ],
  ...over,
});

const show = (onSelectPlayer = vi.fn(), onGameUpdate = vi.fn()) =>
  render(
    <DressingRoomTab
      gameState={gameState}
      onSelectPlayer={onSelectPlayer}
      onGameUpdate={onGameUpdate}
    />,
  );

describe("DressingRoomTab", () => {
  beforeEach(() => {
    service.getDressingRoom.mockReset();
    service.welcomeNewcomer.mockReset();
  });

  /**
   * Given a room with a low mood, a captain with a serious contract concern and a newcomer
   * Then each shows in words with a mark, never colour alone, and a name opens the profile.
   */
  it("shows the room's facts in words and links the players", async () => {
    service.getDressingRoom.mockResolvedValue(room());
    const onSelectPlayer = vi.fn();
    show(onSelectPlayer);

    expect(await screen.findByText("dynamics.moodBand.low")).toBeInTheDocument();
    const leaders = screen.getByRole("region", { name: "dynamics.tier.leader" });
    expect(leaders).toHaveTextContent("dynamics.factor.captain");
    expect(leaders).toHaveTextContent("dynamics.outlook.flat");
    expect(screen.getByText("dynamics.serious")).toBeInTheDocument();
    expect(
      screen.getByText('dynamics.event.moodChanged {"mood":"dynamics.moodBand.low"}'),
    ).toBeInTheDocument();
    fireEvent.click(within(leaders).getByRole("button", { name: "Ana Captain" }));
    expect(onSelectPlayer).toHaveBeenCalledWith("cap");
  });

  /**
   * Given a newcomer not yet welcomed
   * When the manager welcomes him
   * Then the backend is asked once by his id, the game is handed back and the room read again.
   */
  it("welcomes a newcomer and reads the room again", async () => {
    service.getDressingRoom.mockResolvedValue(room());
    service.welcomeNewcomer.mockResolvedValue({ id: "game-after" });
    const onGameUpdate = vi.fn();
    show(vi.fn(), onGameUpdate);

    const button = await screen.findByRole("button", {
      name: 'dynamics.welcome {"player":"Ned New"}',
    });
    button.focus();
    fireEvent.click(button);

    await waitFor(() => expect(onGameUpdate).toHaveBeenCalledWith({ id: "game-after" }));
    expect(service.welcomeNewcomer).toHaveBeenCalledWith("new");
    // The button stays, keeps the focus and says it is done; a second press asks nothing.
    const done = screen.getByRole("button", { name: "dynamics.welcomed" });
    expect(done).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(done);
    expect(service.welcomeNewcomer).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("status")).toHaveTextContent(
      'dynamics.event.welcomed {"player":"Ned New"}',
    );
    await waitFor(() => expect(service.getDressingRoom).toHaveBeenCalledTimes(2));
    expect(screen.getByRole("button", { name: "dynamics.welcomed" })).toHaveFocus();
  });

  /**
   * Given a welcome the backend refuses
   * Then the reason is announced and nothing is handed back.
   */
  it("says why a welcome was refused", async () => {
    service.getDressingRoom.mockResolvedValue(room());
    service.welcomeNewcomer.mockRejectedValue("be.error.dynamics.alreadyWelcomed");
    const onGameUpdate = vi.fn();
    show(vi.fn(), onGameUpdate);

    fireEvent.click(
      await screen.findByRole("button", { name: 'dynamics.welcome {"player":"Ned New"}' }),
    );

    expect(await screen.findByRole("alert")).toHaveTextContent("alreadyWelcomed");
    expect(onGameUpdate).not.toHaveBeenCalled();
  });

  /**
   * Given the room on screen
   * When the manager holds a team meeting from it
   * Then the room is read again: the meeting moved what it shows
   */
  it("reads the room again after a meeting", async () => {
    service.getDressingRoom.mockResolvedValue(room());
    show();
    await screen.findByText("dynamics.moodBand.low");
    expect(service.getDressingRoom).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "team meeting launcher" }));

    await waitFor(() => expect(service.getDressingRoom).toHaveBeenCalledTimes(2));
  });

  /**
   * Given a career just begun, with nothing recorded
   * Then the screen says the evidence is partial and shows empty states, not invented ties.
   */
  it("says when the evidence is partial", async () => {
    service.getDressingRoom.mockResolvedValue(
      room({
        matchesRecorded: 0,
        partialEvidence: true,
        partnerships: [],
        newcomers: [],
        concerns: [],
        events: [],
      }),
    );
    show();

    expect(await screen.findByText(/dynamics\.partialEvidence/)).toBeInTheDocument();
    expect(screen.getByText("dynamics.noPartnerships")).toBeInTheDocument();
    expect(screen.getByText("dynamics.noNewcomers")).toBeInTheDocument();
    expect(screen.getByText("dynamics.noConcerns")).toBeInTheDocument();
  });

  /**
   * Given no club
   * Then nothing is asked of the backend and the screen says why.
   */
  it("asks nothing without a club", () => {
    render(
      <DressingRoomTab
        gameState={{ ...gameState, manager: { team_id: null } } as unknown as GameStateData}
        onSelectPlayer={vi.fn()}
      />,
    );
    expect(screen.getByText("dynamics.noClub")).toBeInTheDocument();
    expect(service.getDressingRoom).not.toHaveBeenCalled();
  });
});
