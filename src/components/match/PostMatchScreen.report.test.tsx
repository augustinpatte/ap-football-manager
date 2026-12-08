import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import PostMatchScreen from "./PostMatchScreen";
import { makeGameState, makeSnapshot } from "./matchScreenFixtures";
import type { MatchEvent } from "./types";
import { ThemeProvider } from "../../context/ThemeContext";
import type { FixtureData } from "../../store/gameStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, params?: Record<string, string | number>) =>
      params?.team ? `${key}:${params.team}` : key,
  }),
}));
Object.defineProperty(window, "matchMedia", {
  writable: true,
  value: vi.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  })),
});

type Stored = NonNullable<FixtureData["result"]>;

const stats = (over: Partial<Record<string, number>> = {}) => ({
  possession_pct: 50,
  shots: 0,
  shots_on_target: 0,
  fouls: 0,
  corners: 0,
  yellow_cards: 0,
  red_cards: 0,
  ...over,
});

const event = (
  event_type: string,
  side: "Home" | "Away",
  over: Partial<MatchEvent> = {},
): MatchEvent => ({
  minute: 12,
  event_type,
  side,
  zone: "",
  player_id: null,
  secondary_player_id: null,
  ...over,
});

function renderScreen(props: Partial<Parameters<typeof PostMatchScreen>[0]> = {}) {
  render(
    <ThemeProvider>
      <PostMatchScreen
        snapshot={makeSnapshot()}
        gameState={makeGameState()}
        userSide="Home"
        isSpectator={false}
        importantEvents={[]}
        onContinue={() => {}}
        onFinish={() => {}}
        {...props}
      />
    </ThemeProvider>,
  );
  fireEvent.click(screen.getByRole("tab", { name: /match\.matchReport/ }));
}

/** What a sighted reader sees: the figure, without the team name a screen reader is also given. */
const visibleText = (node: Element) => {
  const copy = node.cloneNode(true) as Element;
  for (const hidden of Array.from(copy.querySelectorAll(".sr-only"))) hidden.remove();
  return copy.textContent;
};

const row = (label: string) =>
  Array.from(screen.getByRole("group", { name: label }).querySelectorAll("[data-stat-value]")).map(
    visibleText,
  );

/** What a screen reader is given for each figure of a row: the team, then the figure. */
const spokenRow = (label: string) =>
  Array.from(screen.getByRole("group", { name: label }).querySelectorAll("[data-stat-value]")).map(
    (n) => n.textContent,
  );

describe("PostMatchScreen statistics", () => {
  /**
   * Given a classic live match the engine played out, with a missed penalty and a shot on target
   *       among its events, and no stored report yet
   * When the report opens
   * Then the missed penalty and the on-target shot are shots (the old count left both out).
   */
  it("counts a missed penalty and a shot on target in a played-out live timeline", () => {
    const events = [
      event("Goal", "Home"),
      event("PenaltyMiss", "Home"),
      event("ShotOnTarget", "Home"),
      event("ShotOffTarget", "Away"),
      event("Foul", "Away"),
      event("Corner", "Away"),
    ];
    renderScreen({ snapshot: { ...makeSnapshot(), phase: "Finished", events } });
    expect(row("match.shots")).toEqual(["3", "1"]);
    expect(row("match.shotsOnTarget")).toEqual(["2", "0"]);
    expect(row("match.fouls")).toEqual(["0", "1"]);
    expect(row("match.corners")).toEqual(["0", "1"]);
  });

  /**
   * Given a stored result whose report recorded 9 v 6 shots, while the live timeline the screen
   *       holds is thinner and says otherwise
   * When the report opens
   * Then the stored report's figures are shown.
   */
  it("shows the stored report, not a thinner event list, once the career holds the match", () => {
    const storedResult = {
      home_goals: 2,
      away_goals: 1,
      home_scorers: [],
      away_scorers: [],
      report: {
        total_minutes: 90,
        home_stats: stats({ shots: 9, shots_on_target: 4, fouls: 7, corners: 3, red_cards: 1 }),
        away_stats: stats({ shots: 6, shots_on_target: 2, yellow_cards: 2 }),
        events: [],
      },
    } as unknown as Stored;
    renderScreen({
      storedResult,
      snapshot: { ...makeSnapshot(), phase: "Finished", events: [event("Goal", "Home")] },
    });
    expect(row("match.shots")).toEqual(["9", "6"]);
    expect(row("match.redCards")).toEqual(["1", "0"]);
    expect(row("match.yellowCards")).toEqual(["0", "2"]);
  });

  /**
   * Given a finished match with neither a stored report nor a complete timeline
   * When the report opens
   * Then each figure reads as not recorded, not as 0.
   */
  it("never shows zero for a figure nobody recorded", () => {
    renderScreen({ snapshot: { ...makeSnapshot(), phase: "PreKickOff", events: [] } });
    expect(row("match.shots")).toEqual(["–", "–"]);
    expect(row("match.corners")).toEqual(["–", "–"]);
    // Said in words for a screen reader, not by a dash or a tooltip alone.
    expect(screen.getAllByText("match.statNotRecorded").length).toBeGreaterThan(0);
  });

  /**
   * Given a level 2-2 knockout tie the career recorded as won 5-4 on penalties after extra time
   *       (constructed, not a played match), opened with no live shootout snapshot
   * When the post-match page renders
   * Then it shows the shootout tally and "after extra time", and a victory for the shootout winner.
   */
  it("shows the stored shootout and extra time for a managed knockout tie", () => {
    const storedResult = {
      home_goals: 2,
      away_goals: 2,
      home_scorers: [],
      away_scorers: [],
      home_penalties: 5,
      away_penalties: 4,
      report: {
        total_minutes: 120,
        home_stats: stats({ shots: 14 }),
        away_stats: stats({ shots: 11 }),
        events: [],
      },
    } as unknown as Stored;
    renderScreen({
      storedResult,
      snapshot: { ...makeSnapshot(), home_score: 2, away_score: 2 },
    });
    expect(screen.getByText(/match\.pen\s*5–4/)).toBeInTheDocument();
    expect(screen.getByText("match.afterExtraTime")).toBeInTheDocument();
    expect(screen.queryByText("match.fullTime")).not.toBeInTheDocument();
    expect(screen.getByText("match.victory")).toBeInTheDocument();
  });

  /**
   * Given a finished match opened on the post-match page
   * When a statistic's group is read the way a screen reader reads it
   * Then each figure is announced with the team it belongs to, not as two bare numbers.
   */
  it("names the home and away team in each statistic for a screen reader", () => {
    renderScreen({ snapshot: { ...makeSnapshot(), phase: "PreKickOff", events: [] } });
    const [home, away] = spokenRow("match.shots");
    expect(home).toMatch(/^Alpha FC: /);
    expect(away).toMatch(/^Beta FC: /);
  });

  /**
   * Given two post-match reports on one page (a reopened report beside a fresh one)
   * When the page's ids are collected
   * Then no id appears twice, and each tab controls the panel of its own report, not the other's.
   */
  it("gives every id on the page once when two reports coexist", () => {
    const { container } = render(
      <ThemeProvider>
        <PostMatchScreen
          snapshot={makeSnapshot()}
          gameState={makeGameState()}
          userSide="Home"
          isSpectator={false}
          importantEvents={[]}
          onContinue={() => {}}
          onFinish={() => {}}
        />
        <PostMatchScreen
          snapshot={makeSnapshot()}
          gameState={makeGameState()}
          userSide="Home"
          isSpectator={false}
          importantEvents={[]}
          onContinue={() => {}}
          onFinish={() => {}}
        />
      </ThemeProvider>,
    );
    const ids = Array.from(container.querySelectorAll("[id]")).map((node) => node.id);
    expect(ids.length).toBeGreaterThan(0);
    expect(new Set(ids).size).toBe(ids.length);
    const [first, second] = screen.getAllByRole("tab", { name: /match\.matchReport/ });
    const controls = (tab: HTMLElement) => tab.getAttribute("aria-controls") ?? "";
    expect(controls(first)).not.toBe(controls(second));
    expect(controls(first)).toMatch(/-tabpanel-matchReport$/);
  });

  /**
   * Given a regulation match whose clock ran to 104 minutes of stoppage time, and whose report
   *       recorded that extra time was not played
   * When the post-match page renders
   * Then it reads "full time": a long clock is not extra time.
   */
  it("does not call long stoppage time extra time", () => {
    const storedResult = {
      home_goals: 1,
      away_goals: 0,
      home_scorers: [],
      away_scorers: [],
      report: {
        total_minutes: 104,
        extra_time_played: false,
        home_stats: stats({ shots: 9 }),
        away_stats: stats({ shots: 6 }),
        events: [],
      },
    } as unknown as Stored;
    renderScreen({ storedResult, snapshot: { ...makeSnapshot(), home_score: 1, away_score: 0 } });
    expect(screen.queryByText("match.afterExtraTime")).not.toBeInTheDocument();
    expect(screen.getByText("match.fullTime")).toBeInTheDocument();
  });

  /**
   * Given a stored result whose report recorded an own goal and a missed penalty
   * When the report opens with no live event list
   * Then the own goal is listed under the scorers naming its player, and the missed penalty among
   *      the match events.
   */
  it("lists an own goal and a missed penalty from the stored key moments", () => {
    const storedResult = {
      home_goals: 1,
      away_goals: 0,
      home_scorers: [],
      away_scorers: [],
      report: {
        total_minutes: 90,
        home_stats: stats({ shots: 5 }),
        away_stats: stats({ shots: 3 }),
        events: [
          {
            minute: 40,
            event_type: "Goal",
            side: "Home",
            player_id: null,
            secondary_player_id: null,
            own_goal_by: "p2",
          },
          {
            minute: 55,
            event_type: "PenaltyMiss",
            side: "Away",
            player_id: "p2",
            secondary_player_id: null,
            own_goal_by: null,
          },
        ],
      },
    } as unknown as Stored;
    renderScreen({ storedResult, snapshot: { ...makeSnapshot(), home_score: 1, away_score: 0 } });
    expect(screen.getAllByText("40'").length).toBeGreaterThanOrEqual(2); // scorers and match events
    expect(screen.getAllByText(/match\.replayFeed\.ownGoal/).length).toBeGreaterThan(0);
    expect(screen.getByText("55'")).toBeInTheDocument();
    expect(screen.queryByText("match.noGoals")).not.toBeInTheDocument();
  });
});

describe("PostMatchScreen goal sources", () => {
  /**
   * Given a managed match whose stored report keeps goals but not the corners or free kicks before
   *       them
   * When the tactics tab opens
   * Then the goal sources read as not recorded, not as every goal coming from open play.
   */
  it("does not attribute stored goals to open play", () => {
    const storedResult = {
      home_goals: 1,
      away_goals: 0,
      home_scorers: [{ player_id: "p1", minute: 9 }],
      away_scorers: [],
      report: {
        total_minutes: 90,
        home_stats: stats({ shots: 5 }),
        away_stats: stats({ shots: 3 }),
        events: [
          {
            minute: 9,
            event_type: "Goal",
            side: "Home",
            player_id: "p1",
            secondary_player_id: null,
            own_goal_by: null,
          },
        ],
      },
    } as unknown as Stored;
    renderScreen({
      storedResult,
      snapshot: { ...makeSnapshot(), phase: "PreKickOff", home_score: 1, away_score: 0 },
    });
    fireEvent.click(screen.getByRole("tab", { name: /match\.tacticsTab/ }));
    expect(screen.queryByText("match.openPlay")).not.toBeInTheDocument();
    expect(screen.getByText("match.statNotRecorded")).toBeInTheDocument();
  });

  /**
   * Given a classic match the engine played out, whose timeline holds a corner and the goal after it
   * When the tactics tab opens
   * Then the goal is attributed to a corner (the control for the stored-only case above).
   */
  it("attributes a played-out match's goals to what led to them", () => {
    const events = [event("Corner", "Home", { minute: 20 }), event("Goal", "Home", { minute: 21 })];
    renderScreen({
      snapshot: { ...makeSnapshot(), phase: "Finished", home_score: 1, away_score: 0, events },
    });
    fireEvent.click(screen.getByRole("tab", { name: /match\.tacticsTab/ }));
    expect(screen.getByText("match.cornersGoals")).toBeInTheDocument();
    expect(screen.queryByText("match.statNotRecorded")).toBeNull();
  });
});
