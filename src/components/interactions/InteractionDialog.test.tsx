import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameStateData } from "../../store/gameStore";
import type {
  InteractionCommitted,
  InteractionOffer,
  InteractionOutcome,
} from "../../services/interactionService";
import InteractionDialog from "./InteractionDialog";

// The service is the IPC boundary: these tests drive the real dialog against a mocked backend,
// and say so. What the backend does with an identifier is the Rust tests' business.
const service = vi.hoisted(() => ({
  getInteractionOffer: vi.fn(),
  commitInteraction: vi.fn(),
}));
vi.mock("../../services/interactionService", () => service);
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: Record<string, unknown>) => {
      // A backend refusal is a translation key; the real resolver only shows it when it differs.
      if (key.startsWith("be.error.interaction.") && !options?.days) return `refused: ${key}`;
      return options && Object.keys(options).length > 0 ? `${key} ${JSON.stringify(options)}` : key;
    },
  }),
}));

const noOutcome = (over: Partial<InteractionOutcome> = {}): InteractionOutcome => ({
  key: "meeting:2026-08-01",
  kind: "teamMeeting",
  skipped: false,
  alreadyHeld: false,
  positive: 9,
  neutral: 4,
  negative: 3,
  mood: "lifted",
  choices: [],
  matchEffect: null,
  reactions: [
    { player_id: "p1", player_name: "Ana Perez", band: "positive" },
    { player_id: "p2", player_name: "Bo Larsen", band: "negative" },
    { player_id: "p3", player_name: "Cem Yilmaz", band: "neutral" },
  ],
  ...over,
});

function offer(over: Partial<InteractionOffer> = {}): InteractionOffer {
  return {
    kind: "teamMeeting",
    key: "meeting:2026-08-01",
    available: true,
    unavailable: null,
    held: null,
    topics: [
      {
        id: "poorRun",
        variant: "",
        params: { losses: "3", played: "4" },
        options: ["believe", "demand", "calm"],
        targetPlayerId: null,
      },
      {
        id: "focus",
        variant: "",
        params: {},
        options: ["encourage", "standards", "steadyHands"],
        targetPlayerId: null,
      },
    ],
    opponentName: "",
    score: null,
    audience: 16,
    ...over,
  };
}

function committed(outcome: InteractionOutcome): InteractionCommitted {
  return { outcome, changed: true, game: { id: "game-after" } as unknown as GameStateData };
}

describe("InteractionDialog", () => {
  beforeEach(() => {
    service.getInteractionOffer.mockReset();
    service.commitInteraction.mockReset();
  });

  /**
   * Given a meeting with two justified topics
   * When the manager picks a topic and one of its words and confirms
   * Then only identifiers are sent, the reactions are shown in words (not colour alone), and the
   *      game is handed back to the screens behind.
   */
  it("sends identifiers only and shows how the room felt", async () => {
    service.getInteractionOffer.mockResolvedValue(offer());
    service.commitInteraction.mockResolvedValue(committed(noOutcome()));
    const onGameUpdate = vi.fn();
    render(
      <InteractionDialog
        target={{ kind: "teamMeeting" }}
        onClose={vi.fn()}
        onGameUpdate={onGameUpdate}
      />,
    );

    fireEvent.click(await screen.findByLabelText(/interaction\.topic\.teamMeeting\.poorRun/));
    fireEvent.click(
      await screen.findByLabelText(/interaction\.option\.teamMeeting\.poorRun\.believe/),
    );
    fireEvent.click(screen.getByRole("button", { name: "interaction.say" }));

    await waitFor(() => expect(service.commitInteraction).toHaveBeenCalled());
    expect(service.commitInteraction).toHaveBeenCalledWith(
      { kind: "teamMeeting" },
      [{ topic: "poorRun", option: "believe" }],
      false,
    );
    expect(await screen.findByText("interaction.results.mood.lifted")).toBeInTheDocument();
    const rows = within(screen.getByRole("list")).getAllByRole("listitem");
    expect(rows).toHaveLength(3);
    expect(rows[1]).toHaveTextContent("interaction.results.band.negative");
    expect(onGameUpdate).toHaveBeenCalledWith({ id: "game-after" });
  });

  /**
   * Given a confirmed talk
   * Then focus moves to the result (the pressed button is gone), and Escape while the commit is
   *      still in flight does not close the dialog on it.
   */
  it("moves focus to the result and does not close while committing", async () => {
    service.getInteractionOffer.mockResolvedValue(offer({ topics: [offer().topics[1]] }));
    let release: (value: InteractionCommitted) => void = () => {};
    service.commitInteraction.mockReturnValue(
      new Promise<InteractionCommitted>((resolve) => {
        release = resolve;
      }),
    );
    const onClose = vi.fn();
    render(<InteractionDialog target={{ kind: "teamMeeting" }} onClose={onClose} />);
    fireEvent.click(
      await screen.findByLabelText(/interaction\.option\.teamMeeting\.focus\.encourage/),
    );
    fireEvent.click(screen.getByRole("button", { name: "interaction.say" }));

    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();

    release(committed(noOutcome()));
    const verdict = await screen.findByText("interaction.results.mood.lifted");
    await waitFor(() => expect(document.activeElement).toBe(verdict.closest("[tabindex='-1']")));
  });

  /**
   * Given a commit still in flight
   * When the manager presses the button again
   * Then it is sent once: a double click holds one occasion, not two requests.
   */
  it("sends a commit once while it is in flight", async () => {
    service.getInteractionOffer.mockResolvedValue(offer({ topics: [offer().topics[1]] }));
    service.commitInteraction.mockReturnValue(new Promise(() => {}));
    render(<InteractionDialog target={{ kind: "teamMeeting" }} onClose={vi.fn()} />);
    fireEvent.click(
      await screen.findByLabelText(/interaction\.option\.teamMeeting\.focus\.encourage/),
    );
    const say = screen.getByRole("button", { name: "interaction.say" });

    fireEvent.click(say);
    fireEvent.click(say);

    expect(service.commitInteraction).toHaveBeenCalledTimes(1);
  });

  /**
   * Given an occasion that cannot be held now
   * Then the dialog says why in words and offers nothing to confirm.
   */
  it("explains an unavailable occasion", async () => {
    service.getInteractionOffer.mockResolvedValue(
      offer({ available: false, unavailable: { key: "cooldown", days: 5 }, topics: [] }),
    );
    render(<InteractionDialog target={{ kind: "teamMeeting" }} onClose={vi.fn()} />);

    expect(
      await screen.findByText(/be\.error\.interaction\.cooldown.*"days":5/),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "interaction.say" })).toBeNull();
  });

  /**
   * Given a match-bound occasion
   * When the manager skips it
   * Then the skip is sent as a skip (no choices) and the result says nobody was affected.
   */
  it("lets a match talk be skipped without choosing anything", async () => {
    service.getInteractionOffer.mockResolvedValue(
      offer({
        kind: "preMatchTalk",
        topics: [
          {
            id: "even",
            variant: "",
            params: { opponent: "Away FC" },
            options: ["ownGame", "intensity", "takeRisks"],
            targetPlayerId: null,
          },
        ],
      }),
    );
    service.commitInteraction.mockResolvedValue(
      committed(
        noOutcome({
          kind: "preMatchTalk",
          skipped: true,
          reactions: [],
          positive: 0,
          neutral: 0,
          negative: 0,
        }),
      ),
    );
    render(
      <InteractionDialog
        target={{ kind: "preMatchTalk", competitionId: "c", fixtureId: "f" }}
        onClose={vi.fn()}
      />,
    );

    fireEvent.click(await screen.findByRole("button", { name: "interaction.skip" }));

    await waitFor(() =>
      expect(service.commitInteraction).toHaveBeenCalledWith(
        { kind: "preMatchTalk", competitionId: "c", fixtureId: "f" },
        [],
        true,
      ),
    );
    expect(await screen.findByText("interaction.results.skipped")).toBeInTheDocument();
  });

  /**
   * Given a meeting
   * Then there is no skip button (backing out is closing), and closing sends nothing.
   */
  it("has nothing to skip in a meeting and closing sends nothing", async () => {
    service.getInteractionOffer.mockResolvedValue(offer());
    const onClose = vi.fn();
    render(<InteractionDialog target={{ kind: "teamMeeting" }} onClose={onClose} />);
    await screen.findByLabelText(/interaction\.topic\.teamMeeting\.poorRun/);

    expect(screen.queryByRole("button", { name: "interaction.skip" })).toBeNull();
    fireEvent.keyDown(document, { key: "Escape" });

    expect(onClose).toHaveBeenCalled();
    expect(service.commitInteraction).not.toHaveBeenCalled();
  });

  /**
   * Given the backend refuses the request
   * Then the reason is announced, nothing is shown as held, and the manager can try again.
   */
  it("keeps the dialog open and says why when the backend refuses", async () => {
    service.getInteractionOffer.mockResolvedValue(offer({ topics: [offer().topics[1]] }));
    service.commitInteraction.mockRejectedValueOnce("be.error.interaction.optionNotOffered");
    service.commitInteraction.mockResolvedValueOnce(committed(noOutcome()));
    render(<InteractionDialog target={{ kind: "teamMeeting" }} onClose={vi.fn()} />);

    fireEvent.click(
      await screen.findByLabelText(/interaction\.option\.teamMeeting\.focus\.encourage/),
    );
    fireEvent.click(screen.getByRole("button", { name: "interaction.say" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "refused: be.error.interaction.optionNotOffered",
    );
    expect(screen.queryByText("interaction.results.mood.lifted")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "interaction.say" }));
    expect(await screen.findByText("interaction.results.mood.lifted")).toBeInTheDocument();
  });

  /**
   * Given an occasion already used
   * Then what was recorded is shown, with a note that nothing changed, and nothing can be sent.
   */
  it("shows what was recorded for an occasion already held", async () => {
    service.getInteractionOffer.mockResolvedValue(
      offer({ available: false, held: noOutcome({ alreadyHeld: true }), topics: [] }),
    );
    render(<InteractionDialog target={{ kind: "teamMeeting" }} onClose={vi.fn()} />);

    expect(await screen.findByText("interaction.results.alreadyHeld")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "interaction.say" })).toBeNull();
  });

  /**
   * Given a squad member with a long double-barrelled name in the result
   * Then the name is wrapped, never cut with an ellipsis: a clipped surname reads as someone else.
   */
  it("wraps a long name in the result instead of clipping it", async () => {
    const name = "Jean-Baptiste Lefèvre-Dumont";
    service.getInteractionOffer.mockResolvedValue(
      offer({
        available: false,
        held: noOutcome({ reactions: [{ player_id: "p9", player_name: name, band: "neutral" }] }),
        topics: [],
      }),
    );
    render(<InteractionDialog target={{ kind: "teamMeeting" }} onClose={vi.fn()} />);

    const shown = await screen.findByText(name);
    expect(shown.className).toContain("break-words");
    expect(shown.className).not.toContain("truncate");
  });

  /**
   * Given a post-match press conference with two questions
   * When only the first is answered
   * Then a partial set of answers is sent, using the questions' own identifiers, and the texts are
   *      the game's existing ones.
   */
  it("sends a partial press conference by question and answer identifier", async () => {
    service.getInteractionOffer.mockResolvedValue(
      offer({
        kind: "postMatchPress",
        topics: [
          {
            id: "result",
            variant: "loss",
            params: { userScore: "0", oppScore: "2", oppName: "Away FC" },
            options: ["accept", "defiant", "deflect"],
            targetPlayerId: null,
          },
          {
            id: "tactics",
            variant: "loss",
            params: {},
            options: ["detailed", "brief", "evasive"],
            targetPlayerId: null,
          },
        ],
      }),
    );
    service.commitInteraction.mockResolvedValue(committed(noOutcome({ kind: "postMatchPress" })));
    render(
      <InteractionDialog
        target={{ kind: "postMatchPress", competitionId: "c", fixtureId: "f" }}
        onClose={vi.fn()}
      />,
    );

    expect(await screen.findByText(/match\.press\.result\.questions\.loss/)).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText(/match\.press\.result\.responses\.loss\.accept\.text/));
    fireEvent.click(screen.getByRole("button", { name: "interaction.giveAnswers" }));

    await waitFor(() =>
      expect(service.commitInteraction).toHaveBeenCalledWith(
        { kind: "postMatchPress", competitionId: "c", fixtureId: "f" },
        [{ topic: "result", option: "accept" }],
        false,
      ),
    );
  });

  /**
   * Given a pre-match talk
   * Then the dialog says before the words are chosen that they bear on this match, and after
   *      them that they are carried into it.
   */
  it("says what a talk before a match reaches, before and after", async () => {
    service.getInteractionOffer.mockResolvedValue(
      offer({ kind: "preMatchTalk", topics: [offer().topics[1]] }),
    );
    service.commitInteraction.mockResolvedValue(
      committed(noOutcome({ kind: "preMatchTalk", matchEffect: "wholeMatch" })),
    );
    render(<InteractionDialog target={{ kind: "preMatchTalk" }} onClose={vi.fn()} />);

    expect(await screen.findByText("interaction.effectNote.preMatchTalk")).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "interaction.topic.preMatchTalk.focus" })).toHaveAccessibleDescription(
      "interaction.effectNote.preMatchTalk",
    );
    fireEvent.click(screen.getByLabelText(/focus\.encourage/));
    fireEvent.click(screen.getByRole("button", { name: "interaction.say" }));
    expect(await screen.findByText("interaction.results.effect.wholeMatch")).toBeInTheDocument();
  });

  /**
   * Given a half-time talk the match could not take
   * Then the result says it did not reach the match; a meeting says nothing about any match.
   */
  it("says when a half-time talk did not reach the match", async () => {
    service.getInteractionOffer.mockResolvedValue(
      offer({ kind: "halfTimeTalk", held: noOutcome({ kind: "halfTimeTalk" }) }),
    );
    render(<InteractionDialog target={{ kind: "halfTimeTalk" }} onClose={vi.fn()} />);
    expect(await screen.findByText("interaction.results.effect.none")).toBeInTheDocument();
  });

  /**
   * Given a team meeting already held
   * Then its result speaks of no match
   */
  it("says nothing about a match for a meeting", async () => {
    service.getInteractionOffer.mockResolvedValue(offer({ held: noOutcome() }));
    render(<InteractionDialog target={{ kind: "teamMeeting" }} onClose={vi.fn()} />);
    expect(await screen.findByText("interaction.results.mood.lifted")).toBeInTheDocument();
    expect(screen.queryByText(/interaction\.results\.effect/)).not.toBeInTheDocument();
  });
});
