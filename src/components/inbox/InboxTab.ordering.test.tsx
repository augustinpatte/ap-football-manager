import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import i18n, { i18nReady } from "../../i18n";
import type { GameStateData, MessageData } from "../../store/gameStore";
import { useGameStore } from "../../store/gameStore";
import { createSeasonContext, createTeam } from "../../test-utils/factories";
import InboxTab from "./InboxTab";

/**
 * The Inbox's mutations answer with the whole message list, not the whole game, so the answer has
 * no revision of its own. What keeps a slow answer from overwriting newer state is (1) the latest
 * request wins among the inbox's own, and (2) an answer is applied only in the career that asked.
 */

/** Answers the test releases by hand, in the order it chooses. */
const pending: { messageId: string; answer: (list: MessageData[]) => void }[] = [];

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, args?: { messageId?: string }) => {
    if (command === "get_messages_page") return Promise.resolve([]);
    if (command === "get_archived_messages")
      return Promise.resolve({ items: [], next_before: null });
    if (command === "mark_message_read") {
      return new Promise<MessageData[]>((resolve) => {
        pending.push({ messageId: args?.messageId ?? "", answer: resolve });
      });
    }
    return Promise.reject(new Error(`unexpected command ${command}`));
  },
}));

function message(id: string, subject: string, read: boolean): MessageData {
  return {
    id,
    subject,
    body: "Body",
    sender: "Board",
    sender_role: "Chairman",
    date: "2026-08-09",
    read,
    category: "General",
    priority: "Normal",
    actions: [],
    context: {},
  } as unknown as MessageData;
}

function game(careerToken: number, revision: number, messages: MessageData[]): GameStateData {
  return {
    career_token: careerToken,
    state_revision: revision,
    season_context: createSeasonContext(),
    clock: { current_date: "2026-08-10T00:00:00Z", start_date: "2026-07-01T00:00:00Z" },
    manager: {
      display_name: "Jane Doe",
      id: "manager-1",
      first_name: "Jane",
      last_name: "Doe",
      date_of_birth: "1980-01-01",
      nationality: "GB",
      reputation: 50,
      satisfaction: 50,
      fan_approval: 50,
      team_id: "team-1",
      career_stats: {
        matches_managed: 0,
        wins: 0,
        draws: 0,
        losses: 0,
        trophies: 0,
        best_finish: null,
      },
      career_history: [],
    },
    teams: [createTeam()],
    players: [],
    staff: [],
    messages,
    news: [],
    league: null,
    scouting_assignments: [],
    board_objectives: [],
  } as GameStateData;
}

const storedReadFlags = (): Record<string, boolean> =>
  Object.fromEntries(
    (useGameStore.getState().gameState?.messages ?? []).map((m) => [m.id, m.read]),
  );

describe("the Inbox when its answers arrive out of order", () => {
  beforeEach(async () => {
    await i18nReady;
    await i18n.changeLanguage("en");
    pending.length = 0;
    useGameStore.setState({
      gameState: null,
      sessionState: null,
      hasActiveGame: true,
      closedCareerToken: null,
    });
  });

  function openInbox(messages: MessageData[]) {
    useGameStore.getState().setGameState(game(4, 1, messages));
    render(
      <InboxTab
        gameState={useGameStore.getState().gameState as GameStateData}
        onGameUpdate={vi.fn()}
        onNavigate={vi.fn()}
      />,
    );
  }

  /**
   * Given two unread messages and the manager opens one and then the other before either answer
   *       has come back
   * When the answers arrive newest first and then the older one
   * Then the store keeps the newer answer: the older list (which shows the second message unread)
   *      never overwrites it
   */
  it("keeps_the_answer_to_the_latest_request_when_the_earlier_one_arrives_last", async () => {
    openInbox([message("m1", "First notice", false), message("m2", "Second notice", false)]);
    fireEvent.click(screen.getByText("First notice"));
    fireEvent.click(screen.getByText("Second notice"));
    await waitFor(() => expect(pending).toHaveLength(2));
    const [first, second] = pending;

    second?.answer([message("m1", "First notice", false), message("m2", "Second notice", true)]);
    await waitFor(() => expect(storedReadFlags()).toEqual({ m1: false, m2: true }));
    await act(async () => {
      first?.answer([message("m1", "First notice", true), message("m2", "Second notice", false)]);
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(storedReadFlags()).toEqual({ m1: false, m2: true });
  });

  /**
   * Given the manager opened an unread message in career 4 and the answer is slow
   * When the player has meanwhile started career 5 whose inbox holds other mail
   * Then the slow answer is dropped and career 5's mail is untouched
   */
  it("does_not_put_an_earlier_careers_mail_into_the_career_now_shown", async () => {
    openInbox([message("old1", "Old career mail", false)]);
    fireEvent.click(screen.getByText("Old career mail"));
    await waitFor(() => expect(pending).toHaveLength(1));

    useGameStore.getState().setGameState(game(5, 1, [message("new1", "New career mail", false)]));
    await act(async () => {
      pending[0]?.answer([message("old1", "Old career mail", true)]);
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(useGameStore.getState().gameState?.career_token).toBe(5);
    expect(storedReadFlags()).toEqual({ new1: false });
  });
});
