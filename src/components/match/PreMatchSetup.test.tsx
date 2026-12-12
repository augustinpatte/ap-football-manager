import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import PreMatchSetup from "./PreMatchSetup";
import { ratingTierClass } from "../../lib/ratingTier";
import type { FixtureData, GameStateData, LeagueData } from "../../store/gameStore";
import type { MatchSnapshot } from "./types";

// Mock the few external dependencies PreMatchSetup pulls in at render time so we
// can exercise the real component tree (the opponent scout panel in particular).
vi.mock("../../hooks/useRatingTiers", async () => {
  const { cannedRatingTiersModule } = await import("../../test-utils/ratingTiers");
  return cannedRatingTiersModule();
});
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, opts?: unknown) => {
      if (key === "tournaments.competitions.nationalCup") return "Copa Nacional";
      if (typeof opts === "string") return opts;
      if (opts && typeof opts === "object" && "defaultValue" in opts) {
        return (opts as { defaultValue: string }).defaultValue;
      }
      return key;
    },
    i18n: { language: "en" },
  }),
}));
// The real resolver needs the full i18n instance; its own behaviour is tested in backendI18n.test.ts.
vi.mock("../../utils/backendI18n", () => ({
  resolveBackendKeyError: (error: unknown, fallback: string) => {
    const message = typeof error === "string" ? error : error instanceof Error ? error.message : "";
    return message.startsWith("be.error.") ? `resolved:${message}` : fallback;
  },
}));
vi.mock("../../context/ThemeContext", () => ({
  useTheme: () => ({ isDark: false, toggleTheme: vi.fn() }),
}));

function enginePlayer(over: Record<string, unknown>): Record<string, unknown> {
  return {
    id: "p",
    name: "Player",
    position: "Midfielder",
    condition: 100,
    pace: 50,
    stamina: 50,
    strength: 50,
    agility: 50,
    passing: 50,
    shooting: 50,
    tackling: 50,
    dribbling: 50,
    defending: 50,
    positioning: 50,
    vision: 50,
    decisions: 50,
    composure: 50,
    aggression: 50,
    teamwork: 50,
    leadership: 50,
    handling: 50,
    reflexes: 50,
    aerial: 50,
    ovr: 60,
    traits: [],
    ...over,
  };
}

const homePlayers = [
  enginePlayer({ id: "h-gk", name: "Home GK", position: "Goalkeeper" }),
  enginePlayer({ id: "h-df", name: "Home Def", position: "Defender" }),
  enginePlayer({ id: "h-mf", name: "Home Mid", position: "Midfielder" }),
  enginePlayer({ id: "h-fw", name: "Home Fwd", position: "Forward" }),
];
const awayPlayers = [
  enginePlayer({ id: "a-gk", name: "Away GK", position: "Goalkeeper" }),
  enginePlayer({ id: "a-fw", name: "Away Fwd", position: "Forward" }),
];

const emptySetPieces = {
  free_kick_taker: null,
  corner_taker: null,
  penalty_taker: null,
  captain: null,
};

function snapshot(awayRoster: Record<string, unknown>[] = awayPlayers): Record<string, unknown> {
  return {
    home_team: {
      id: "home1",
      name: "Home FC",
      formation: "4-4-2",
      play_style: "Balanced",
      players: homePlayers,
    },
    away_team: {
      id: "away1",
      name: "Away FC",
      formation: "4-3-3", // distinct from home, so it only appears in the opponent panel
      play_style: "Counter",
      players: awayRoster,
    },
    home_bench: [],
    away_bench: [],
    home_set_pieces: emptySetPieces,
    away_set_pieces: emptySetPieces,
  };
}

function gameState(): Record<string, unknown> {
  return {
    clock: { current_date: "2026-08-01" },
    players: [],
    teams: [
      {
        id: "home1",
        name: "Home FC",
        short_name: "HOM",
        colors: { primary: "#10b981", secondary: "#1a3a6b" },
      },
      {
        id: "away1",
        name: "Away FC",
        short_name: "AWY",
        colors: { primary: "#6366f1", secondary: "#1a3a6b" },
      },
    ],
  };
}

function renderSetup(
  currentFixture?: FixtureData,
  competitions?: LeagueData[],
  awayRoster?: Record<string, unknown>[],
) {
  const state = gameState();
  if (competitions) state.competitions = competitions;
  return render(
    <PreMatchSetup
      // The two fixtures build partial objects deliberately — this test exercises the setup
      // screen, not the full match snapshot — so the cast is the honest spelling of "stands in
      // for". It goes through `unknown` because the shapes genuinely do not overlap, and the
      // two `eslint-disable` lines it used to carry were decorative: there is no ESLint here.
      snapshot={snapshot(awayRoster) as unknown as MatchSnapshot}
      gameState={state as unknown as GameStateData}
      currentFixture={currentFixture}
      userSide="Home"
      onStart={vi.fn()}
      onUpdateSnapshot={vi.fn()}
    />,
  );
}

describe("PreMatchSetup opponent scout panel", () => {
  beforeEach(() => {
    // Each test says what the backend answers about the opposition's ratings.
    vi.mocked(invoke).mockReset();
  });

  /** Given the opponent tab, then the report on that club is offered there. */
  it("offers the opponent report on the opponent tab", () => {
    renderSetup();
    fireEvent.click(screen.getByRole("button", { name: /match\.opponent/ }));
    expect(screen.getByRole("button", { name: "analysis.opponent.title" })).toBeInTheDocument();
  });

  /** Given a pre-match token, when its player name is hovered,
   * then its summary appears outside the clipped pitch. */
  it("shows a pre-match token summary when its name is hovered", () => {
    renderSetup();
    const control = screen.getByRole("button", { name: "Home GK" });
    fireEvent.mouseEnter(within(control).getByText("HOME GK"));
    const tooltip = screen.getByRole("tooltip");
    expect(tooltip).toHaveTextContent("squad.pitchTokenTooltip");
    expect(control).not.toContainElement(tooltip);
  });

  /** Given a pre-match token, when its player control receives keyboard focus,
   * then its summary is visible and described without replacing the player's name. */
  it("keeps the pre-match player name while describing its focused token", () => {
    renderSetup();
    const control = screen.getByRole("button", { name: "Home GK" });
    act(() => control.focus());
    expect(control).toHaveFocus();
    expect(control).toHaveAccessibleName("Home GK");
    expect(control).toHaveAccessibleDescription("squad.pitchTokenTooltip");
    expect(screen.getByRole("tooltip")).toHaveTextContent("squad.pitchTokenTooltip");
    expect(screen.getByRole("tooltip")).toHaveAttribute(
      "id",
      control.getAttribute("aria-describedby"),
    );
    act(() => control.blur());
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });

  /** Given a focused player and its visible tooltip, when Escape is pressed,
   * then the tooltip closes while focus and the accessible description remain. */
  it("dismisses the focused player tooltip with Escape without moving focus", () => {
    renderSetup();
    const control = screen.getByRole("button", { name: "Home GK" });
    act(() => control.focus());
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
    fireEvent.keyDown(control, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
    expect(control).toHaveFocus();
    expect(control).toHaveAccessibleDescription("squad.pitchTokenTooltip");
  });

  it("scouts the opponent squad on the Opponent tab", () => {
    renderSetup();

    // Default "Your Team" view: opponent players are not listed.
    expect(screen.queryByText("Away Fwd")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: /Away FC/ }));

    // The opponent scout panel lists the opponent's players by name.
    expect(screen.getByText("Away GK")).toBeTruthy();
    expect(screen.getByText("Away Fwd")).toBeTruthy();
  });

  /**
   * Given opponent players rated 76 and 77 (and key stats of 76 and 77), either side of the A-tier
   *       cut-off
   * When the opponent scout panel lists them
   * Then each rating and key stat takes the colour of its backend tier (B and A).
   */
  it("colours the opponent's ratings and key stats by their backend tier", async () => {
    // His division's players read exactly.
    vi.mocked(invoke).mockResolvedValue({
      "a-b": { kind: "exact", ovr: 76 },
      "a-a": { kind: "exact", ovr: 77 },
    });
    renderSetup(undefined, undefined, [
      enginePlayer({ id: "a-b", name: "Away B", position: "Forward", ovr: 76, shooting: 76 }),
      enginePlayer({ id: "a-a", name: "Away A", position: "Forward", ovr: 77, shooting: 77 }),
    ]);

    fireEvent.click(screen.getByRole("button", { name: /Away FC/ }));
    await waitFor(() => expect(screen.getAllByText("77").length).toBeGreaterThan(0));

    // The coloured element is the figure itself, or the wrapper around its aria-hidden text.
    const statsOf = (name: string, rating: string) =>
      within(screen.getByText(name).closest("div.flex") as HTMLElement)
        .getAllByText(rating)
        .map((element) => element.closest(".tabular-nums"))
        .filter((element): element is Element => element !== null);
    // The rating and the shooting stat of each player: an empty list must not pass the loops below.
    const aTier = statsOf("Away A", "77");
    const bTier = statsOf("Away B", "76");
    expect(aTier.length).toBeGreaterThanOrEqual(2);
    expect(bTier.length).toBeGreaterThanOrEqual(2);
    for (const element of aTier) {
      expect(element).toHaveClass(...ratingTierClass("A", "text").split(" "));
    }
    for (const element of bTier) {
      expect(element).toHaveClass(...ratingTierClass("B", "text").split(" "));
    }
  });

  /**
   * Given an opponent from another division, rated 83 with a shooting stat of 81, whom nobody has
   *       scouted, and a second whom a scout reported on
   * When the opponent scout panel lists them
   * Then the first shows dashes for his rating and key stats, the second the scout's range, and
   *      neither true value is anywhere on screen
   */
  it("shows an unscouted opponent as dashes and a scouted one as a range", async () => {
    vi.mocked(invoke).mockResolvedValue({
      "a-u": { kind: "standing", standing: "elite" },
      "a-s": {
        kind: "estimate",
        low: 66,
        high: 74,
        confidence: "moderate",
        current: true,
        scouted_on: "2026-07-20",
      },
    });
    renderSetup(undefined, undefined, [
      enginePlayer({ id: "a-u", name: "Away Unknown", position: "Forward", ovr: 83, shooting: 81 }),
      enginePlayer({ id: "a-s", name: "Away Seen", position: "Forward", ovr: 70, shooting: 69 }),
    ]);

    fireEvent.click(screen.getByRole("button", { name: /Away FC/ }));

    await waitFor(() => expect(screen.getAllByText("66–74").length).toBeGreaterThan(0));
    expect(screen.queryByText("83")).toBeNull();
    expect(screen.queryByText("81")).toBeNull();
    expect(screen.queryByText("70")).toBeNull();
    expect(screen.queryByText("69")).toBeNull();
    const unknownRow = screen.getByText("Away Unknown").closest("div.flex") as HTMLElement;
    expect(within(unknownRow).getAllByText("—").length).toBeGreaterThanOrEqual(2);
  });

  it("shows the translated competition name for the current named cup fixture", () => {
    const fixture: FixtureData = {
      competitive: true,
      advancing_team_id: null,
      id: "cup-match",
      competition_id: "cup-2026",
      competition: "Cup",
      matchday: 1,
      date: "2026-08-01",
      home_team_id: "home1",
      away_team_id: "away1",
      status: "Scheduled",
      result: null,
    };
    renderSetup(fixture, [
      {
        id: "cup-2026",
        name: "National Cup",
        name_key: "tournaments.competitions.nationalCup",
        season: 2026,
        fixtures: [fixture],
        standings: [],
      },
    ]);

    expect(screen.getByText("Copa Nacional")).toBeInTheDocument();
  });
});

describe("PreMatchSetup line-up changes that fail", () => {
  const mockedInvoke = vi.mocked(invoke);

  function startersAndBench(): Record<string, unknown> {
    const starters = [
      enginePlayer({ id: "s-gk", name: "S GK", position: "Goalkeeper" }),
      ...[1, 2, 3, 4].map((n) =>
        enginePlayer({ id: `s-df${n}`, name: `S Def ${n}`, position: "Defender" }),
      ),
      ...[1, 2, 3, 4].map((n) =>
        enginePlayer({ id: `s-mf${n}`, name: `S Mid ${n}`, position: "Midfielder" }),
      ),
      ...[1, 2].map((n) =>
        enginePlayer({ id: `s-fw${n}`, name: `S Fwd ${n}`, position: "Forward" }),
      ),
    ];
    const bench = [1, 2, 3].map((n) =>
      enginePlayer({ id: `b-df${n}`, name: `B Def ${n}`, position: "Defender", ovr: 90 }),
    );
    const base = snapshot() as Record<string, Record<string, unknown> | unknown>;
    return {
      ...base,
      home_team: { ...(base.home_team as Record<string, unknown>), players: starters },
      home_bench: bench,
    };
  }

  /**
   * The line-up commands answer in this order. The opponent's ratings are asked for on every
   * render and are answered apart, so they do not use up an answer meant for a swap.
   */
  function answerInOrder(answers: Array<Record<string, unknown> | Error>) {
    const queue = [...answers];
    mockedInvoke.mockReset();
    mockedInvoke.mockImplementation(async (command: string) => {
      if (command === "get_player_ratings") return {};
      const next = queue.shift();
      if (next instanceof Error) throw next;
      return next;
    });
  }

  function renderWith(onUpdateSnapshot: (snap: MatchSnapshot) => void) {
    return render(
      <PreMatchSetup
        snapshot={startersAndBench() as unknown as MatchSnapshot}
        gameState={gameState() as unknown as GameStateData}
        userSide="Home"
        onStart={vi.fn()}
        onUpdateSnapshot={onUpdateSnapshot}
      />,
    );
  }

  /**
   * Given three better defenders on the bench, so Auto-Select needs three swaps,
   * When the third swap is refused after two were applied,
   * Then the screen is refreshed with the line-up after the second swap (the backend already
   *      holds it) and the manager is told the rest could not be done.
   */
  it("shows the swaps that were applied and says so when auto-select stops part way", async () => {
    const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    answerInOrder([
      { marker: "after-first" },
      { marker: "after-second" },
      new Error("swap refused"),
    ]);
    const onUpdateSnapshot = vi.fn();
    renderWith(onUpdateSnapshot);

    fireEvent.click(screen.getByRole("button", { name: "match.autoSelectXI" }));

    expect(await screen.findByRole("alert")).toBeInTheDocument();
    const lineUpCalls = mockedInvoke.mock.calls.filter(
      ([command]) => command !== "get_player_ratings",
    );
    expect(lineUpCalls).toHaveLength(3);
    expect(onUpdateSnapshot).toHaveBeenCalledTimes(1);
    expect(onUpdateSnapshot).toHaveBeenCalledWith({ marker: "after-second" });
    consoleErrorSpy.mockRestore();
  });

  /** Given a formation change the backend refuses, then the manager is told and nothing is shown as changed. */
  it("says so when a formation change is refused", async () => {
    const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    answerInOrder([new Error("refused")]);
    const onUpdateSnapshot = vi.fn();
    renderWith(onUpdateSnapshot);

    fireEvent.click(screen.getByRole("combobox", { name: "tactics.formation" }));
    fireEvent.click(screen.getByRole("option", { name: "4-3-3" }));

    expect(await screen.findByRole("alert")).toBeInTheDocument();
    expect(onUpdateSnapshot).not.toHaveBeenCalled();
    consoleErrorSpy.mockRestore();
  });
});

describe("PreMatchSetup pitch tokens and the selected player", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockResolvedValue({});
  });

  /**
   * Given the user's pitch with eleven tokens
   * When it is drawn
   * Then no token carries a role selector: the controls that used to sit inside every card (and
   *      overlap their neighbours) are gone from the pitch, and the one role control is the panel's
   */
  it("keeps_role_selectors_off_the_pitch_tokens", () => {
    renderSetup();

    const token = screen.getByRole("button", { name: "Home GK" });
    expect(within(token).queryByRole("combobox")).toBeNull();
    expect(screen.queryByRole("combobox", { name: /role/i })).toBeNull();
    expect(screen.getByText("match.selectedPlayer.hint")).toBeInTheDocument();
  });

  /**
   * Given the pitch
   * When a player is selected
   * Then the panel names him and offers his role control, and selecting him again clears it
   */
  it("shows_the_selected_players_role_control_in_the_panel", () => {
    renderSetup();

    fireEvent.click(screen.getByRole("button", { name: "Home GK" }));

    const panel = screen.getByRole("region", { name: "match.selectedPlayer.title" });
    expect(within(panel).getByText("Home GK")).toBeInTheDocument();
    expect(within(panel).getByRole("combobox")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Home GK" }));
    expect(screen.getByText("match.selectedPlayer.hint")).toBeInTheDocument();
  });

  /**
   * Given the pitch with its side panels
   * When the focus toggle is used
   * Then the side panels step aside and come back
   */
  it("lets_the_pitch_take_the_whole_width_and_back", () => {
    renderSetup();
    const toggle = screen.getByRole("button", { name: "match.pitchFocus.expand" });
    const setPieces = screen.getByText("match.setPiecesCaptain");

    expect(toggle).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(toggle);

    // One constant name, so "pressed" means the same thing to a screen reader.
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(setPieces.closest(".hidden")).not.toBeNull();
    // The selected player's role control is still on screen with the side panels away.
    fireEvent.click(screen.getByRole("button", { name: "Home GK" }));
    const panel = screen.getByRole("region", { name: "match.selectedPlayer.title" });
    expect(panel.closest(".hidden")).toBeNull();
    expect(within(panel).getByRole("combobox")).toBeInTheDocument();

    fireEvent.click(toggle);
    expect(setPieces.closest(".hidden")).toBeNull();
  });
});
