import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { DressingRoom } from "../../services/dynamicsService";
import type { GameStateData } from "../../store/gameStore";
import DressingRoomTab from "./DressingRoomTab";

// The service is the IPC boundary; what the backend reads out of a career is the Rust tests'.
const service = vi.hoisted(() => ({
  getDressingRoom: vi.fn(),
  welcomeNewcomer: vi.fn(),
  respondToConcern: vi.fn(),
}));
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
  // Not the game state's own career token or club: the answer must name what the room was read
  // from, so wiring it from anywhere else shows here.
  careerToken: 7,
  clubId: "club-x",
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
    {
      firstId: "cap",
      firstName: "Ana Captain",
      secondId: "b",
      secondName: "Ben",
      starts: 9,
      since: "2027-01-10",
      lineup: "oneOutside",
    },
  ],
  newcomers: [
    { playerId: "new", name: "Ned New", arrivedOn: "2027-02-01", appearances: 1, welcomed: false },
  ],
  concerns: [
    {
      playerId: "cap",
      name: "Ana Captain",
      category: "Contract",
      serious: true,
      influential: true,
      options: ["listen", "decline"],
      answeredOn: null,
    },
  ],
  replies: [],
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
    service.respondToConcern.mockReset();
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
  /**
   * Given an influential player's serious concern with two answers on offer,
   * When the manager answers one,
   * Then the backend is asked for exactly that answer for that player and the room is updated,
   * and the buttons are only the backend's own options.
   */
  it("offers the backend's answers to a serious concern and sends the chosen one", async () => {
    service.getDressingRoom.mockResolvedValue(room());
    const updated = { manager: { team_id: "club" } } as unknown as GameStateData;
    service.respondToConcern.mockResolvedValue(updated);
    const onGameUpdate = vi.fn();
    show(vi.fn(), onGameUpdate);

    const group = await screen.findByRole("group", { name: /dynamics\.replyTo.*Ana Captain/ });
    const labels = within(group)
      .getAllByRole("button")
      .map((b) => b.textContent);
    expect(labels).toEqual(["dynamics.reply.listen", "dynamics.reply.decline"]);
    fireEvent.click(within(group).getByRole("button", { name: "dynamics.reply.listen" }));

    // What the screen showed travels with the answer: the career and club of this room and the
    // kind of grievance on the row, so a stale request cannot land on anything else.
    await waitFor(() =>
      expect(service.respondToConcern).toHaveBeenCalledWith("cap", "listen", {
        careerToken: 7,
        clubId: "club-x",
        category: "Contract",
      }),
    );
    await waitFor(() => expect(onGameUpdate).toHaveBeenCalledWith(updated));
  });

  /**
   * Given an answer is accepted and the refreshed room no longer offers him any,
   * Then focus is not left on the page body: it moves to his row, and answering again announces again.
   */
  it("keeps keyboard focus in the room after an answer", async () => {
    const rooms = [
      room(),
      room({
        concerns: [
          {
            playerId: "cap",
            name: "Ana Captain",
            category: "Contract",
            serious: true,
            influential: true,
            options: [],
            answeredOn: "2027-02-22",
          },
        ],
      }),
    ];
    service.getDressingRoom.mockImplementation(
      async () => rooms[service.respondToConcern.mock.calls.length > 0 ? 1 : 0],
    );
    service.respondToConcern.mockResolvedValue({
      manager: { team_id: "club" },
    } as unknown as GameStateData);
    const view = show(vi.fn(), vi.fn());
    const listen = await screen.findByRole("button", { name: "dynamics.reply.listen" });
    listen.focus();
    fireEvent.click(listen);
    await waitFor(() => expect(service.respondToConcern).toHaveBeenCalledTimes(1));
    view.rerender(
      <DressingRoomTab
        gameState={{ ...gameState, career_token: 2 } as GameStateData}
        onSelectPlayer={vi.fn()}
        onGameUpdate={vi.fn()}
      />,
    );
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "dynamics.reply.listen" })).toBeNull(),
    );
    await waitFor(() => expect(document.activeElement).not.toBe(document.body));
    expect(document.activeElement?.id).toBe("concern-cap");
  });

  /**
   * Given the backend refuses an answer (he was answered lately),
   * Then the reason is shown to the player as an alert and the room is not claimed updated.
   */
  it("shows a refused answer's reason and does not pretend it was given", async () => {
    service.getDressingRoom.mockResolvedValue(room());
    service.respondToConcern.mockRejectedValue("be.error.dynamics.concernAnsweredLately");
    const onGameUpdate = vi.fn();
    show(vi.fn(), onGameUpdate);

    fireEvent.click(await screen.findByRole("button", { name: "dynamics.reply.decline" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "refused: be.error.dynamics.concernAnsweredLately",
    );
    expect(onGameUpdate).not.toHaveBeenCalled();
  });

  /**
   * Given a concern already answered, with the record of the answer,
   * Then no answer buttons are offered, the day is shown, and the record says that his concern
   * still stands.
   */
  it("shows no buttons after an answer and keeps the record visible", async () => {
    service.getDressingRoom.mockResolvedValue(
      room({
        concerns: [
          {
            playerId: "cap",
            name: "Ana Captain",
            category: "Contract",
            serious: true,
            influential: true,
            options: [],
            answeredOn: "2027-02-20",
          },
        ],
        replies: [
          {
            date: "2027-02-20",
            playerId: "cap",
            playerName: "Ana Captain",
            response: "listen",
            trustBefore: 50,
            trustAfter: 52,
            stillUnresolved: true,
          },
        ],
      }),
    );
    show();

    expect(await screen.findByText(/dynamics\.answeredOn/)).toBeInTheDocument();
    // And why there is nothing more to choose, not a silent absence of buttons.
    expect(screen.getByText("dynamics.answeredNoMore")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "dynamics.reply.listen" })).toBeNull();
    const record = screen.getByRole("region", { name: "dynamics.yourAnswers" });
    expect(record).toHaveTextContent("dynamics.replyLine");
    expect(record).toHaveTextContent('"before":50');
    expect(record).toHaveTextContent('"after":52');
  });

  /**
   * Given a recorded partnership with its first start and one partner outside the likely eleven,
   * Then the evidence and the observation are both on screen, and no instruction is.
   */
  it("shows a partnership's evidence and where it stands in the eleven", async () => {
    service.getDressingRoom.mockResolvedValue(room());
    show();
    expect(await screen.findByText(/dynamics\.partnershipSince/)).toBeInTheDocument();
    expect(screen.getByText("dynamics.lineup.oneOutside")).toBeInTheDocument();
  });

  /** Given a leader who left, Then the room's recent events say so by name. */
  it("lists a leader's departure among what happened lately", async () => {
    service.getDressingRoom.mockResolvedValue(
      room({
        events: [
          {
            date: "2027-02-20",
            kind: "leaderLeft",
            playerId: "x",
            playerName: "Old Skipper",
            band: null,
          },
        ],
      }),
    );
    show();
    expect(await screen.findByText(/dynamics\.event\.leaderLeft/)).toHaveTextContent("Old Skipper");
  });
});
